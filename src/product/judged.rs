//! Makes an answer out of the facts of a product.

use {
    super::facts::{FactSink, Fault, Look},
    crate::{
        comparison::{Described, ResultComparison, ResultError, Verdict},
        judge::{Answer, ProductErrorKind, Task},
        rdf::{Comparison, ComparisonError, GoalResult},
    },
    std::fmt::{self, Display, Formatter},
};

/// What a product says that its facts are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sent {
    Facts {
        contradiction: bool,
    },
    Report,
    Nodes,
    Solutions,
    Boolean(bool),
    /// A result in the format that was asked for.
    Written,
}

/// The answer that the facts give, and a word about it for people.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Judged {
    pub(crate) answer:    Answer,
    pub(crate) detail:    Option<String>,
    /// The answer is right, except that nobody could look whether the blank
    /// nodes of the input are the right ones, and why.
    pub(crate) unchecked: Option<String>,
    /// The answer is right, except that a calculated value has another
    /// spelling.
    pub(crate) spelled:   bool,
}

impl Judged {
    /// The answer when a product says that its result is a contradiction, where
    /// the question has no place for that.
    pub(super) fn no_contradiction() -> Self {
        Answer::error(
            ProductErrorKind::Protocol,
            "\"contradiction\" must be false for this question",
        )
        .into()
    }
}

impl From<Answer> for Judged {
    fn from(answer: Answer) -> Self {
        Self {
            answer,
            detail: None,
            unchecked: None,
            spelled: false,
        }
    }
}

impl Display for Sent {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Facts { .. } => "facts",
            Self::Report => "the facts of a report",
            Self::Nodes => "nodes",
            Self::Solutions => "rows",
            Self::Boolean(_) => "yes or no",
            Self::Written => "a file with a result",
        })
    }
}

impl FactSink {
    /// The answer, after the last fact.
    pub(crate) fn judge(self, sent: Sent) -> Judged {
        let plain = Judged::from;
        if self.task.is_about_a_statement() {
            return self.judge_statement(sent);
        }
        let contradiction = match (sent, self.task) {
            (Sent::Report, Task::Validation) |
            (Sent::Nodes, Task::Evaluation) => false,
            (Sent::Facts { .. }, Task::Validation | Task::Evaluation) |
            (
                Sent::Report |
                Sent::Nodes |
                Sent::Solutions |
                Sent::Boolean(_) |
                Sent::Written,
                _,
            ) => {
                return plain(Answer::error(
                    ProductErrorKind::Internal,
                    format!("{sent} are no answer to this question"),
                ));
            },
            (Sent::Facts { contradiction }, _) => contradiction,
        };
        match self.task {
            Task::Derivation if contradiction => {
                return Judged::no_contradiction();
            },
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
            return plain(fault.into());
        }
        let result = match self.look {
            Look::Nothing if self.task == Task::Reading => {
                return plain(Answer::Accepted)
            },
            // A question about a statement was judged above.
            Look::Nothing | Look::Statement(_) => {
                return plain(Answer::Unsupported(
                    "the suite has no N-Triples version to compare the facts \
                     with"
                        .to_owned(),
                ));
            },
            Look::Result(comparison) => return Self::judge_result(&comparison),
            Look::Goal(search) => {
                search.finish().map(|result| {
                    match result {
                        GoalResult::Found => plain(Answer::Proved),
                        GoalResult::Missing(missing) => {
                            Judged {
                                detail: Some(
                                    Described {
                                        what:  "missing",
                                        facts: &missing,
                                    }
                                    .to_string(),
                                ),
                                ..Answer::NotDerived.into()
                            }
                        },
                    }
                })
            },
            Look::Compare { expected, given } => {
                expected.compare(&given).map(|result| {
                    plain(match result {
                        Comparison::Same => Answer::ExpectedResult,
                        Comparison::Different { missing, extra } => {
                            Answer::OtherResult(Described::difference(
                                &missing, &extra,
                            ))
                        },
                    })
                })
            },
        };
        result.unwrap_or_else(|error| plain(error.into()))
    }

    fn judge_result(comparison: &ResultComparison) -> Judged {
        let error = |error: &ResultError| {
            if let ResultError::Limit(limit) = error {
                return Answer::from(*limit).into();
            }
            Judged::from(Answer::error(
                if error.is_limit() {
                    ProductErrorKind::Limit
                } else {
                    ProductErrorKind::Internal
                },
                format!("the result can't be judged: {error}"),
            ))
        };
        let conforms = match comparison.given_conforms() {
            Ok(conforms) => conforms,
            Err(wrong) => return error(&wrong),
        };
        match (comparison.compare(), conforms) {
            (Err(wrong), _) => error(&wrong),
            (Ok(Verdict::Same { unchecked }), conforms) => {
                Judged {
                    unchecked,
                    ..conforms
                        .map_or(Answer::ExpectedResult, |conforms| {
                            Answer::ExpectedReport { conforms }
                        })
                        .into()
                }
            },
            (Ok(Verdict::Different(how)), None) => {
                Answer::OtherResult(how).into()
            },
            (Ok(Verdict::Different(how)), Some(conforms)) => {
                Judged {
                    detail: Some(how),
                    ..if conforms {
                        Answer::Conforms
                    } else {
                        Answer::DoesNotConform
                    }
                    .into()
                }
            },
        }
    }
}

impl From<Fault> for Answer {
    fn from(fault: Fault) -> Self {
        match fault {
            Fault::Limit(limit) => limit.into(),
            Fault::Other(why) => Self::error(ProductErrorKind::Internal, why),
        }
    }
}

impl From<ComparisonError> for Answer {
    /// Too many steps say nothing about the product: another order of its
    /// facts could need fewer. Too many facts are its own doing.
    fn from(error: ComparisonError) -> Self {
        match error {
            ComparisonError::Steps { .. } => {
                Self::NotDecided(error.to_string())
            },
            ComparisonError::Facts { .. } | ComparisonError::Text { .. } => {
                Self::error(ProductErrorKind::Limit, error.to_string())
            },
        }
    }
}
