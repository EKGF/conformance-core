//! What a check on a query or an update expects, and what a product gave.

use {
    super::{
        ExpectedDataset,
        FormatError,
        QueryResult,
        ResultFormat,
        RowRules,
        compare::RowVerdict,
    },
    crate::{
        comparison::Described,
        rdf::{Comparison, ComparisonError, ComparisonLimit, Fact, FactSet},
    },
    tokio::io::{AsyncRead, AsyncReadExt},
};

/// The longest file with a result, in bytes. Real results of tests have a few
/// thousand.
const MAX_TEXT: u64 = 64 * 1024 * 1024;

/// The right answer.
#[derive(Debug)]
pub(crate) enum Expectation {
    /// The query or the update must fail, so no result is right.
    Failure,
    Result(QueryResult),
    /// The result, written in a format.
    Written(ResultFormat, QueryResult),
    Graph(FactSet),
    Dataset(ExpectedDataset),
}

/// What a product says that it gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StatementAnswer {
    Solutions,
    Boolean(bool),
    Facts,
    /// A file with the result in the format that was asked for.
    Written,
}

/// What came out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Finding {
    Same {
        other_spelling: bool,
    },
    Different(String),
    NotDecided(String),
    /// What the product sent is no result at all, and why.
    Unusable(FormatError),
}

impl Expectation {
    /// What is wrong with the suite, if this can't be the expected result.
    pub(crate) fn mistake(&self, rules: &RowRules) -> Option<String> {
        let (Self::Result(QueryResult::Rows(rows)) |
        Self::Written(_, QueryResult::Rows(rows))) = self
        else {
            return None;
        };
        let mut calculated = rules.calculated.iter();
        if let Some(name) =
            calculated.find(|name| rows.column(name.as_str()).is_err())
        {
            return Some(format!("the result has no column ?{name}"));
        }
        (rules.ordered && rows.rows().iter().any(|row| row.place.is_none()))
            .then(|| "the order counts, but a row has no number".to_owned())
    }

    /// Compares what the product gave: facts, or the text of a file.
    pub(crate) fn judge(
        &self,
        answer: StatementAnswer,
        (facts, text): (FactSet, &[u8]),
        rules: &RowRules,
        limit: ComparisonLimit,
    ) -> Finding {
        use StatementAnswer as A;
        match (self, answer) {
            (Self::Failure, _) => {
                Finding::Different(
                    "there is a result, but the right answer is that it fails"
                        .to_owned(),
                )
            },
            (Self::Graph(expected), A::Facts) => {
                Finding::facts(expected.compare(&facts))
            },
            (Self::Dataset(expected), A::Facts) => {
                Finding::facts(expected.compare(facts))
            },
            (Self::Result(expected), A::Boolean(given)) => {
                expected.judge(&QueryResult::Boolean(given), rules, limit)
            },
            (Self::Result(expected), A::Solutions) => {
                match QueryResult::from_facts(&facts, limit) {
                    Err(error) => Finding::Unusable(error),
                    Ok(QueryResult::Rows(rows)) if !rows.is_numbered() => {
                        Finding::Unusable(FormatError::wrong(
                            "each row needs an rs:index of its own",
                        ))
                    },
                    Ok(given) => expected.judge(&given, rules, limit),
                }
            },
            (Self::Written(format, expected), A::Written) => {
                match format.read(text, limit) {
                    // The product was asked to write this format, so a mistake
                    // in the file is a wrong answer.
                    Err(FormatError::Wrong(why)) => {
                        Finding::Different(format!(
                            "the file is not in the format: {why}"
                        ))
                    },
                    Err(limit) => Finding::Unusable(limit),
                    Ok(given) => {
                        let datatypes = format.datatypes();
                        let rules = RowRules { datatypes, ..rules.clone() };
                        expected.judge(&given, &rules, limit)
                    },
                }
            },
            (_, other) => {
                Finding::Different(format!(
                    "{} where {} is expected",
                    other.what(),
                    self.what()
                ))
            },
        }
    }

    const fn what(&self) -> &'static str {
        match self {
            Self::Failure => "a failure",
            Self::Result(QueryResult::Rows(_)) => "a result with rows",
            Self::Result(QueryResult::Boolean(_)) => "yes or no",
            Self::Written(..) => "a file with the result",
            Self::Graph(_) => "a graph",
            Self::Dataset(_) => "a dataset",
        }
    }
}

impl StatementAnswer {
    const fn what(self) -> &'static str {
        match self {
            Self::Solutions => "rows",
            Self::Boolean(_) => "yes or no",
            Self::Facts => "facts",
            Self::Written => "a file",
        }
    }

    /// Reads a file with a result, up to the limit.
    pub(crate) async fn text(
        source: impl AsyncRead + Unpin,
    ) -> std::io::Result<Result<Vec<u8>, ComparisonError>> {
        let mut text = Vec::new();
        source.take(MAX_TEXT + 1).read_to_end(&mut text).await?;
        Ok(if text.len() as u64 > MAX_TEXT {
            Err(ComparisonError::Text { limit: MAX_TEXT })
        } else {
            Ok(text)
        })
    }
}

impl QueryResult {
    fn judge(
        &self,
        given: &Self,
        rules: &RowRules,
        limit: ComparisonLimit,
    ) -> Finding {
        match (self, given) {
            (Self::Boolean(expected), Self::Boolean(given)) => {
                if expected == given {
                    Finding::Same { other_spelling: false }
                } else {
                    Finding::Different(format!("{given} instead of {expected}"))
                }
            },
            (Self::Rows(expected), Self::Rows(given)) => {
                match expected.compare(given, rules, limit) {
                    RowVerdict::Same { other_spelling } => {
                        Finding::Same { other_spelling }
                    },
                    RowVerdict::Different(how) => Finding::Different(how),
                    RowVerdict::NotDecided(why) => Finding::NotDecided(why),
                }
            },
            (Self::Rows(_), Self::Boolean(_)) => {
                Finding::Different("yes or no where rows are expected".into())
            },
            (Self::Boolean(_), Self::Rows(_)) => {
                Finding::Different("rows where yes or no is expected".into())
            },
        }
    }
}

impl Finding {
    fn facts(comparison: Result<Comparison, ComparisonError>) -> Self {
        match comparison {
            Ok(Comparison::Same) => Self::Same { other_spelling: false },
            Ok(Comparison::Different { missing, extra }) => {
                Self::Different(Described::difference(&missing, &extra))
            },
            Err(error @ ComparisonError::Steps { .. }) => {
                Self::NotDecided(error.to_string())
            },
            Err(error) => Self::Unusable(error.into()),
        }
    }
}

/// Keeps the facts of a product until it answers.
#[derive(Debug)]
pub(crate) struct Given {
    facts: FactSet,
    text:  Vec<u8>,
}

impl Given {
    pub(crate) fn new(limit: ComparisonLimit) -> Self {
        Self { facts: FactSet::new(limit), text: Vec::new() }
    }

    pub(crate) fn see(&mut self, fact: Fact) -> Result<(), ComparisonError> {
        self.facts.insert(fact)
    }

    pub(crate) fn write(&mut self, text: Vec<u8>) { self.text = text; }

    pub(crate) fn into_parts(self) -> (FactSet, Vec<u8>) {
        (self.facts, self.text)
    }
}
