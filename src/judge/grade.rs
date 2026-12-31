//! What an answer is worth. All of this is a pure function of check and answer.

use {
    super::{Answer, ProductErrorKind},
    crate::index::{Check, CheckKind},
    serde::{Deserialize, Serialize},
    std::fmt,
};

/// The result of a check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Grade {
    /// The right answer.
    Passed,
    /// The product found nothing, and there is nothing to find. A product
    /// that does nothing gets this too, so it is always shown apart.
    PassedNothingFound,
    /// Not the right answer.
    Failed(Failure),
    /// The product does not claim to do this. That is no failure.
    Unsupported,
    /// There is a result, but nobody can say whether it is the right one:
    /// matching its blank nodes takes too many steps. That is neither a pass
    /// nor a failure.
    NotDecided,
    /// The check itself is wrong, so it says nothing about the product.
    Erratum(ErratumAnswer),
}

/// The way in which a check failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum Failure {
    /// The opposite of the right answer.
    WrongAnswer,
    /// The product found nothing, but there is something to find.
    NothingFound,
    /// Validation: whether the data conforms is right, but the report is not
    /// the expected one, or there is none.
    ConformanceOnly,
    /// An answer to another question. This is a mistake in the plug-in.
    AnswerToAnotherQuestion,
    /// The product says that a document is wrong.
    ErrorSyntax,
    /// The product met a limit of its own.
    ErrorLimit,
    /// Another error of the product.
    ErrorInternal,
    /// The process did not follow the protocol.
    ErrorProtocol,
    /// A panic, or the end of the process.
    Crash,
    /// No answer in time.
    TimeLimit,
}

/// The answer to a check that is wrong itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErratumAnswer {
    /// The answer that is right according to the erratum.
    AsCorrected,
    /// Another answer.
    Other,
    /// Nobody can say what is right.
    NoRightAnswer,
}

impl Grade {
    /// The results that don't fail a check by themselves.
    pub(crate) const NO_FAILURE: [Self; 6] = [
        Self::Passed,
        Self::PassedNothingFound,
        Self::Unsupported,
        Self::Erratum(ErratumAnswer::AsCorrected),
        Self::Erratum(ErratumAnswer::Other),
        Self::Erratum(ErratumAnswer::NoRightAnswer),
    ];

    /// The name in files and messages for programs.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::PassedNothingFound => "passed-nothing-found",
            Self::Failed(_) => "failed",
            Self::Unsupported => "unsupported",
            Self::NotDecided => "not-decided",
            Self::Erratum(ErratumAnswer::AsCorrected) => "erratum-as-corrected",
            Self::Erratum(ErratumAnswer::Other) => "erratum-other",
            Self::Erratum(ErratumAnswer::NoRightAnswer) => {
                "erratum-no-right-answer"
            },
        }
    }
}

impl Check {
    /// What this answer is worth.
    #[must_use]
    pub fn grade(&self, answer: &Answer) -> Grade {
        let grade = |kind: CheckKind| kind.grade(answer);
        if self.errata.is_empty() ||
            matches!(
                answer,
                Answer::Unsupported(_) | Answer::NotDecided(_)
            )
        {
            return grade(self.kind());
        }
        Grade::Erratum(match self.corrected.map(grade) {
            None => ErratumAnswer::NoRightAnswer,
            // The expected report of such a check is wrong too, so only whether
            // the data conforms can be right.
            Some(
                Grade::Passed |
                Grade::PassedNothingFound |
                Grade::Failed(Failure::ConformanceOnly),
            ) => ErratumAnswer::AsCorrected,
            Some(_) => ErratumAnswer::Other,
        })
    }
}

impl CheckKind {
    /// What this answer is worth, when nothing is wrong with the check.
    #[must_use]
    pub const fn grade(self, answer: &Answer) -> Grade {
        use {
            Answer as A,
            Failure as F,
            Grade::{Failed, Passed, PassedNothingFound},
        };
        match answer {
            A::Unsupported(_) => return Grade::Unsupported,
            A::NotDecided(_) => return Grade::NotDecided,
            A::Crash(_) => return Failed(F::Crash),
            A::TimeLimit(_) => return Failed(F::TimeLimit),
            A::Error(error) => {
                return Failed(match error.kind {
                    ProductErrorKind::Syntax => F::ErrorSyntax,
                    ProductErrorKind::Limit => F::ErrorLimit,
                    ProductErrorKind::Internal => F::ErrorInternal,
                    ProductErrorKind::Protocol => F::ErrorProtocol,
                });
            },
            _ => {},
        }
        match (self, answer) {
            (Self::Entails, A::Proved) |
            (Self::NotEntails, A::Refuted) |
            (Self::Consistent, A::Consistent) |
            (Self::Inconsistent, A::Inconsistent) |
            (Self::Read, A::Accepted | A::ExpectedResult) |
            (Self::Refuse, A::Refused) |
            (Self::Same, A::Same) |
            (
                Self::Closure |
                Self::Write |
                Self::Derive |
                Self::Evaluate |
                Self::Query |
                Self::Update |
                Self::WriteResult,
                A::ExpectedResult,
            ) |
            (Self::Member, A::Member) |
            (Self::NotMember, A::NotMember) |
            (Self::Conforms, A::ExpectedReport { conforms: true }) |
            (Self::Violates, A::ExpectedReport { conforms: false }) |
            (
                Self::ValidateFails |
                Self::DeriveFails |
                Self::EvaluateFails |
                Self::QueryFails |
                Self::UpdateFails,
                A::Failure(_),
            ) => Passed,
            (Self::NotEntails, A::NotDerived) |
            (Self::Consistent, A::NoneFound) => PassedNothingFound,
            (Self::Entails, A::NotDerived) |
            (Self::Inconsistent, A::NoneFound) => Failed(F::NothingFound),
            (Self::Conforms, A::Conforms) |
            (Self::Violates, A::DoesNotConform) => Failed(F::ConformanceOnly),
            (Self::Entails, A::Refuted) |
            (Self::NotEntails, A::Proved) |
            (Self::Consistent, A::Inconsistent) |
            (Self::Inconsistent, A::Consistent) |
            (Self::Read, A::Refused | A::OtherResult(_)) |
            (
                Self::Refuse,
                A::Accepted | A::ExpectedResult | A::OtherResult(_),
            ) |
            (Self::Same, A::Different(_)) |
            (Self::Closure | Self::Write, A::OtherResult(_)) |
            (Self::Member, A::NotMember) |
            (Self::NotMember, A::Member) |
            (
                Self::Conforms | Self::Violates | Self::ValidateFails,
                A::Conforms | A::DoesNotConform | A::ExpectedReport { .. },
            ) |
            (
                Self::Derive |
                Self::DeriveFails |
                Self::Evaluate |
                Self::EvaluateFails |
                Self::Query |
                Self::QueryFails |
                Self::Update |
                Self::UpdateFails |
                Self::WriteResult,
                A::ExpectedResult | A::OtherResult(_),
            ) |
            (
                Self::Conforms |
                Self::Violates |
                Self::Derive |
                Self::Evaluate |
                Self::Query |
                Self::Update |
                Self::WriteResult,
                A::Failure(_),
            ) => Failed(F::WrongAnswer),
            _ => Failed(F::AnswerToAnotherQuestion),
        }
    }
}

impl fmt::Display for Grade {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Passed => f.write_str("passed"),
            Self::PassedNothingFound => f.write_str("passed, nothing found"),
            Self::Failed(failure) => write!(f, "failed: {failure}"),
            Self::Unsupported => f.write_str("not supported"),
            Self::NotDecided => f.write_str("not decided"),
            Self::Erratum(ErratumAnswer::AsCorrected) => {
                f.write_str("erratum, answer as corrected")
            },
            Self::Erratum(ErratumAnswer::Other) => {
                f.write_str("erratum, other answer")
            },
            Self::Erratum(ErratumAnswer::NoRightAnswer) => {
                f.write_str("erratum, no answer is known to be right")
            },
        }
    }
}

/// The name that the file of known failures uses.
impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::WrongAnswer => "wrong-answer",
            Self::NothingFound => "nothing-found",
            Self::ConformanceOnly => "conformance-only",
            Self::AnswerToAnotherQuestion => "answer-to-another-question",
            Self::ErrorSyntax => "error-syntax",
            Self::ErrorLimit => "error-limit",
            Self::ErrorInternal => "error-internal",
            Self::ErrorProtocol => "error-protocol",
            Self::Crash => "crash",
            Self::TimeLimit => "time-limit",
        })
    }
}
