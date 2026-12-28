//! Judges the result of a query or an update.

use {
    super::{
        facts::{FactSink, Look},
        judged::{Judged, Sent},
    },
    crate::{
        index::{Case, CheckQuestion, Document, ExpectedAnswer, ResultForm},
        judge::{Answer, ProductErrorKind, Task},
        rdf::{ComparisonError, ComparisonLimit, Fact},
        results::{
            Datatypes,
            Expectation,
            ExpectedDataset,
            Finding,
            FormatError,
            Given,
            QueryResult,
            ResultFormat,
            RowRules,
            StatementAnswer,
        },
        suite::{Suite, SuiteError},
    },
    tokio::io::AsyncReadExt,
};

/// The right result, and what the product sends.
#[derive(Debug)]
pub(super) struct StatementLook {
    expected: Expectation,
    rules:    RowRules,
    given:    Given,
    limit:    ComparisonLimit,
}

impl Task {
    pub(super) const fn is_about_a_statement(self) -> bool {
        matches!(
            self,
            Self::Querying | Self::Updating | Self::ResultWriting
        )
    }

    /// Whether this can be an answer to the question.
    const fn takes(self, sent: Sent) -> bool {
        match sent {
            Sent::Facts { .. } => {
                matches!(self, Self::Querying | Self::Updating)
            },
            Sent::Solutions | Sent::Boolean(_) => {
                matches!(self, Self::Querying)
            },
            Sent::Written => matches!(self, Self::ResultWriting),
            Sent::Report | Sent::Nodes => false,
        }
    }
}

impl StatementLook {
    /// Reads what the check expects. None for the other kinds.
    pub(super) async fn new(
        suite: &Suite,
        case: &Case,
        question: &CheckQuestion,
        limit: ComparisonLimit,
    ) -> Result<Option<Self>, SuiteError> {
        let reader = Reader { suite, case, limit };
        let (expected, answer) = match question {
            CheckQuestion::QueryFails { .. } |
            CheckQuestion::UpdateFails { .. } => (Expectation::Failure, None),
            CheckQuestion::Query { expected, .. } => {
                (reader.result(expected).await?, Some(expected))
            },
            CheckQuestion::WriteResult { expected, write_as, .. } => {
                let Some(format) = ResultFormat::of(write_as) else {
                    // The index was looked at, so this never happens.
                    return Ok(None);
                };
                (
                    reader.written(expected, format).await?,
                    Some(expected),
                )
            },
            CheckQuestion::Update { result, .. } => {
                let mut dataset = ExpectedDataset::new(limit);
                for graph in result {
                    let Some(document) = case.document(&graph.document) else {
                        continue;
                    };
                    let facts = FactSink::read(suite, document, limit).await?;
                    dataset
                        .add(graph.graph.as_ref(), facts)
                        .map_err(|error| wrong(document, &error))?;
                }
                (Expectation::Dataset(dataset), None)
            },
            _ => return Ok(None),
        };
        let rules = answer.map_or_else(RowRules::default, |answer| {
            RowRules {
                ordered:    answer.ordered,
                reduced:    answer.reduced,
                calculated: answer.calculated.clone(),
                datatypes:  if matches!(
                    expected,
                    Expectation::Written(ResultFormat::Csv, _)
                ) {
                    Datatypes::Lost
                } else {
                    Datatypes::Known
                },
            }
        });
        if let (Some(why), Some(answer)) = (expected.mistake(&rules), answer) &&
            let Some(document) = case.document(&answer.result)
        {
            return Err(wrong(document, &why));
        }
        let given = Given::new(limit);
        Ok(Some(Self { expected, rules, given, limit }))
    }

    pub(super) fn see(&mut self, fact: Fact) -> Result<(), ComparisonError> {
        self.given.see(fact)
    }

    pub(super) fn write(&mut self, text: Vec<u8>) { self.given.write(text); }

    fn judge(self, answer: StatementAnswer) -> Finding {
        let Self { expected, rules, given, limit } = self;
        let (facts, text) = given.into_parts();
        expected.judge(answer, (facts, &text), &rules, limit)
    }
}

impl FactSink {
    /// The answer to a question about a query or an update.
    pub(super) fn judge_statement(self, sent: Sent) -> Judged {
        let internal = |why: String| {
            Judged::from(Answer::error(ProductErrorKind::Internal, why))
        };
        let answer = match sent {
            Sent::Solutions => StatementAnswer::Solutions,
            Sent::Boolean(answer) => StatementAnswer::Boolean(answer),
            Sent::Written => StatementAnswer::Written,
            Sent::Facts { .. } | Sent::Report | Sent::Nodes => {
                StatementAnswer::Facts
            },
        };
        let Look::Statement(look) = self.look else {
            return internal("the question is about no statement".to_owned());
        };
        if !self.task.takes(sent) {
            return internal(format!("{sent} are no answer to this question"));
        }
        if sent == (Sent::Facts { contradiction: true }) {
            return Judged::no_contradiction();
        }
        if let Some(fault) = self.fault {
            return Answer::from(fault).into();
        }
        match look.judge(answer) {
            Finding::Same { other_spelling } => {
                Judged {
                    spelled: other_spelling,
                    ..Answer::ExpectedResult.into()
                }
            },
            Finding::Different(how) => Answer::OtherResult(cut(how)).into(),
            Finding::NotDecided(why) => Answer::NotDecided(why).into(),
            Finding::Unusable(FormatError::Limit(limit)) => {
                Answer::from(limit).into()
            },
            Finding::Unusable(FormatError::Wrong(why)) => {
                let why = format!("the result can't be judged: {why}");
                internal(cut(why))
            },
        }
    }
}

/// The longest message about a wrong result, in characters. The values in it
/// come from the product, and can have any length.
const LONGEST: usize = 10_000;

fn cut(mut text: String) -> String {
    if let Some((at, _)) = text.char_indices().nth(LONGEST) {
        text.truncate(at);
        text.push('…');
    }
    text
}

/// Reads expected results.
struct Reader<'s> {
    suite: &'s Suite,
    case:  &'s Case,
    limit: ComparisonLimit,
}

fn wrong(document: &Document, why: &impl ToString) -> SuiteError {
    SuiteError::Facts { path: document.path.clone(), why: why.to_string() }
}

impl Reader<'_> {
    fn document(&self, expected: &ExpectedAnswer) -> Option<&Document> {
        self.case.document(&expected.result)
    }

    async fn result(
        &self,
        expected: &ExpectedAnswer,
    ) -> Result<Expectation, SuiteError> {
        let Some(document) = self.document(expected) else {
            return Ok(Expectation::Failure);
        };
        let facts = FactSink::read(self.suite, document, self.limit).await?;
        if expected.form == ResultForm::Graph {
            return Ok(Expectation::Graph(facts));
        }
        let result = QueryResult::from_facts(&facts, self.limit)
            .map_err(|error| wrong(document, &error))?;
        Self::fits(&result, expected.form, document)?;
        Ok(Expectation::Result(result))
    }

    /// An expected file in CSV is read as such. The other formats keep all
    /// that facts can say.
    async fn written(
        &self,
        expected: &ExpectedAnswer,
        format: ResultFormat,
    ) -> Result<Expectation, SuiteError> {
        if format != ResultFormat::Csv {
            return Ok(match self.result(expected).await? {
                Expectation::Result(result) => {
                    Expectation::Written(format, result)
                },
                other => other,
            });
        }
        let Some(document) = self.document(expected) else {
            return Ok(Expectation::Failure);
        };
        let mut text = Vec::new();
        let mut file = self.suite.open(document).await?;
        file.read_to_end(&mut text)
            .await
            .map_err(|error| wrong(document, &error))?;
        let result = format
            .read(&text, self.limit)
            .map_err(|error| wrong(document, &error))?;
        Self::fits(&result, expected.form, document)?;
        Ok(Expectation::Written(format, result))
    }

    fn fits(
        result: &QueryResult,
        form: ResultForm,
        document: &Document,
    ) -> Result<(), SuiteError> {
        let is_boolean = matches!(result, QueryResult::Boolean(_));
        if is_boolean == (form == ResultForm::Boolean) {
            Ok(())
        } else {
            Err(wrong(
                document,
                &"it has another form than the check says",
            ))
        }
    }
}
