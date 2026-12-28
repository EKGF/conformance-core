//! Takes the facts of a product and makes an answer out of them.

use {
    super::question::goal_facts,
    crate::{
        index::{Case, Check, CheckQuestion, Document},
        judge::{Answer, ProductErrorKind, Task},
        rdf::{
            Comparison,
            ComparisonError,
            ComparisonLimit,
            Fact,
            FactReader,
            FactSet,
            FactSyntax,
            GoalResult,
            GoalSearch,
            ReadError,
            TermPlaces,
        },
        suite::{Suite, SuiteError},
    },
    std::fmt::Write as _,
    tokio::io::AsyncRead,
};

/// The most facts that are named in a message.
const SHOWN: usize = 10;

/// Takes the facts of a product, one at a time.
///
/// Each call returns after the fact has been looked at, so a product can't
/// send faster than the facts are judged.
#[derive(Debug)]
pub struct FactSink {
    task:  Task,
    look:  Look,
    fault: Option<ComparisonError>,
}

#[derive(Debug)]
enum Look {
    /// Looks for a goal.
    Goal(Box<GoalSearch>),
    /// Keeps the facts for a comparison with the expected ones.
    Compare { expected: FactSet, given: FactSet },
    /// The suite has nothing to compare the facts with.
    Nothing,
}

/// The sink takes no more facts.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SinkError {
    /// There are too many facts.
    #[error(transparent)]
    Limit(#[from] ComparisonError),
    /// The facts are not N-Triples or N-Quads.
    #[error("the facts can't be read: {0}")]
    Read(#[from] ReadError),
}

/// The answer that the facts give, and a word about it for people.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Judged {
    pub(crate) answer: Answer,
    pub(crate) detail: Option<String>,
}

impl FactSink {
    /// The sink for a check. It reads the expected facts, if the suite has
    /// them.
    pub(super) async fn for_check(
        suite: &Suite,
        case: &Case,
        check: &Check,
        limit: ComparisonLimit,
    ) -> Result<Self, SuiteError> {
        let task = check.kind().task();
        let expected = match &check.question {
            CheckQuestion::Entails { goal, .. } |
            CheckQuestion::NotEntails { goal, .. } |
            CheckQuestion::Closure { goal, .. } => goal_facts(case, goal),
            CheckQuestion::Read { document } |
            CheckQuestion::Write { document, .. } => case.as_facts(document),
            _ => None,
        };
        let look = match expected {
            None => Look::Nothing,
            Some(document) => {
                let expected = Self::read(suite, document, limit).await?;
                if task == Task::Entailment {
                    Look::Goal(Box::new(GoalSearch::new(expected, limit)))
                } else {
                    Look::Compare { expected, given: FactSet::new(limit) }
                }
            },
        };
        Ok(Self { task, look, fault: None })
    }

    async fn read(
        suite: &Suite,
        document: &Document,
        limit: ComparisonLimit,
    ) -> Result<FactSet, SuiteError> {
        let wrong = |why: String| {
            SuiteError::Facts { path: document.path.clone(), why }
        };
        let syntax = if document.media_type.as_str() == "application/n-triples"
        {
            FactSyntax::NTriples
        } else {
            FactSyntax::NQuads
        };
        // A recorded closure may have a literal as a subject.
        let mut reader = FactReader::new(suite.open(document).await?, syntax)
            .places(TermPlaces::Generalized);
        let mut facts = FactSet::new(limit);
        while let Some(fact) = reader
            .next()
            .await
            .map_err(|error| wrong(error.to_string()))?
        {
            facts
                .insert(fact)
                .map_err(|error| wrong(error.to_string()))?;
        }
        Ok(facts)
    }

    /// Takes one fact.
    ///
    /// # Errors
    /// When there are too many facts. The product should stop then.
    #[allow(
        clippy::unused_async,
        clippy::unused_async_trait_impl,
        reason = "a sink that has to wait must fit in here later"
    )]
    pub async fn send(&mut self, fact: Fact) -> Result<(), SinkError> {
        if let Some(fault) = self.fault {
            return Err(fault.into());
        }
        let result = match &mut self.look {
            Look::Goal(search) => search.see(&fact),
            Look::Compare { given, .. } => given.insert(fact),
            Look::Nothing => Ok(()),
        };
        self.fault = result.err();
        Ok(result?)
    }

    /// Takes all facts of a stream of N-Quads. N-Triples is a part of N-Quads.
    /// Any term may stand in any place, because rules can give such facts.
    ///
    /// # Errors
    /// When a line is wrong or there are too many facts.
    pub async fn send_all(
        &mut self,
        source: impl AsyncRead + Unpin,
    ) -> Result<(), SinkError> {
        let mut reader = FactReader::new(source, FactSyntax::NQuads)
            .places(TermPlaces::Generalized);
        while let Some(fact) = reader.next().await? {
            self.send(fact).await?;
        }
        Ok(())
    }

    /// The answer, after the last fact.
    pub(crate) fn judge(self, contradiction: bool) -> Judged {
        let plain = |answer| Judged { answer, detail: None };
        match self.task {
            // From a contradiction follows everything.
            Task::Entailment if contradiction => return plain(Answer::Proved),
            Task::Consistency if contradiction => {
                return plain(Answer::Inconsistent)
            },
            Task::Consistency => return plain(Answer::NoneFound),
            Task::Sameness | Task::Membership => {
                return plain(Answer::error(
                    ProductErrorKind::Internal,
                    "facts are no answer to this question",
                ));
            },
            _ => {},
        }
        if let Some(fault) = self.fault {
            return plain(Answer::error(
                ProductErrorKind::Limit,
                fault.to_string(),
            ));
        }
        let result = match self.look {
            Look::Nothing if self.task == Task::Reading => {
                return plain(Answer::Accepted)
            },
            Look::Nothing => {
                return plain(Answer::Unsupported(
                    "the suite has no N-Triples version to compare the facts \
                     with"
                        .to_owned(),
                ));
            },
            Look::Goal(search) => {
                search.finish().map(|result| {
                    match result {
                        GoalResult::Found => plain(Answer::Proved),
                        GoalResult::Missing(missing) => {
                            Judged {
                                answer: Answer::NotDerived,
                                detail: Some(show("missing", &missing)),
                            }
                        },
                    }
                })
            },
            Look::Compare { expected, given } => {
                expected.compare(&given).map(|result| {
                    plain(match result {
                        Comparison::Same => Answer::Same,
                        Comparison::Different { missing, extra } => {
                            Answer::Different(format!(
                                "{}\n{}",
                                show("missing", &missing),
                                show("extra", &extra)
                            ))
                        },
                    })
                })
            },
        };
        result.unwrap_or_else(|error| {
            plain(Answer::error(
                ProductErrorKind::Limit,
                error.to_string(),
            ))
        })
    }
}

fn show(what: &str, facts: &[Fact]) -> String {
    let mut text = format!("{} facts {what}", facts.len());
    for fact in facts.iter().take(SHOWN) {
        // Writing to a String can't fail.
        let _ = write!(text, "\n  {fact}");
    }
    if facts.len() > SHOWN {
        let _ = write!(text, "\n  and {} more", facts.len() - SHOWN);
    }
    text
}
