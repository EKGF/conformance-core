//! What a product can answer.

use {
    crate::index::CheckKind,
    serde::{Deserialize, Serialize},
    std::{fmt, time::Duration},
};

/// What a product is asked. Unlike the kind of a check, it does not tell the
/// right answer.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum Task {
    /// Is the premise consistent?
    Consistency,
    /// Does the goal follow from the premise?
    Entailment,
    /// Which facts follow from the premise?
    Closure,
    /// Can the document be read?
    Reading,
    /// Do the two documents have the same content?
    Sameness,
    /// Write the document in another syntax. Is the content still the same?
    Writing,
    /// Is each document in the profile?
    Membership,
    /// Does the data conform to the shapes? What does the report say?
    Validation,
    /// Which new facts do the rules give?
    Derivation,
    /// Which nodes does the expression give?
    Evaluation,
    /// What does the query give?
    Querying,
    /// What is in the dataset after the update?
    Updating,
    /// Write what the query gives in one of the formats for results.
    ResultWriting,
}

impl CheckKind {
    /// What a product is asked for this kind of check.
    #[must_use]
    pub const fn task(self) -> Task {
        match self {
            Self::Consistent | Self::Inconsistent => Task::Consistency,
            Self::Entails | Self::NotEntails => Task::Entailment,
            Self::Closure => Task::Closure,
            Self::Read | Self::Refuse => Task::Reading,
            Self::Same => Task::Sameness,
            Self::Write => Task::Writing,
            Self::Member | Self::NotMember => Task::Membership,
            Self::Conforms | Self::Violates | Self::ValidateFails => {
                Task::Validation
            },
            Self::Derive | Self::DeriveFails => Task::Derivation,
            Self::Evaluate | Self::EvaluateFails => Task::Evaluation,
            Self::Query | Self::QueryFails => Task::Querying,
            Self::Update | Self::UpdateFails => Task::Updating,
            Self::WriteResult => Task::ResultWriting,
        }
    }
}

impl fmt::Display for Task {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Consistency => "consistency",
            Self::Entailment => "entailment",
            Self::Closure => "closure",
            Self::Reading => "reading",
            Self::Sameness => "sameness",
            Self::Writing => "writing",
            Self::Membership => "membership",
            Self::Validation => "validation",
            Self::Derivation => "derivation",
            Self::Evaluation => "evaluation",
            Self::Querying => "querying",
            Self::Updating => "updating",
            Self::ResultWriting => "result-writing",
        })
    }
}

/// The answer of a product, or what happened instead of one.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Answer {
    /// Entailment: the goal follows.
    Proved,
    /// Entailment: the goal certainly does not follow.
    Refuted,
    /// Entailment: the product found no proof. That says nothing about the
    /// goal.
    NotDerived,
    /// Consistency: the premise certainly has no contradiction.
    Consistent,
    /// Consistency: the premise has a contradiction.
    Inconsistent,
    /// Consistency: the product found no contradiction. There may be one.
    NoneFound,
    /// Reading: the document is right.
    Accepted,
    /// Reading: the document is wrong.
    Refused,
    /// Sameness: both documents have the same content.
    Same,
    /// Sameness: the content differs, and how.
    Different(String),
    /// What the product sent is the expected result: for closure, reading,
    /// writing, derivation, evaluation, querying, updating and result writing.
    /// The runner finds this out; a product sends its facts, nodes or rows.
    ExpectedResult,
    /// The same tasks: what the product sent is another result, and how it
    /// differs. The runner finds this out too.
    OtherResult(String),
    /// Membership: each document is in the profile.
    Member,
    /// Membership: at least one document is not in the profile.
    NotMember,
    /// Validation: the data conforms. The report is not the expected one, or
    /// there is none.
    Conforms,
    /// Validation: the data doesn't conform. The report is not the expected
    /// one, or there is none.
    DoesNotConform,
    /// Validation: the report is the expected one. The runner finds this out;
    /// a product sends its report and returns [`Reply::Report`].
    ///
    /// [`Reply::Report`]: crate::product::Reply::Report
    ExpectedReport {
        /// What the report says.
        conforms: bool,
    },
    /// The product decided that these shapes, rules or this expression can't
    /// be used, or that the query or update fails, and why. Any other trouble
    /// is an [`Answer::Error`].
    Failure(String),
    /// The runner can't find out whether the result is the right one, and why.
    /// A product never gives this answer.
    NotDecided(String),
    /// The product does not claim to do this, and why.
    Unsupported(String),
    /// The product stopped with an error.
    Error(ProductError),
    /// The product broke down: a panic, or the end of its process.
    Crash(String),
    /// The product gave no answer in time.
    TimeLimit(Duration),
}

impl Answer {
    /// An error of the product.
    #[must_use]
    pub fn error(kind: ProductErrorKind, message: impl Into<String>) -> Self {
        Self::Error(ProductError { kind, message: message.into() })
    }

    /// The answer when a product gives it itself. Some answers are only for
    /// the runner, which looks at what the product sent.
    pub(crate) fn of_product(self) -> Self {
        match self {
            Self::ExpectedResult |
            Self::OtherResult(_) |
            Self::NotDecided(_) |
            Self::ExpectedReport { .. } => {
                Self::error(
                    ProductErrorKind::Internal,
                    format!("only the runner can say {self:?}"),
                )
            },
            answer => answer,
        }
    }
}

impl fmt::Display for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Proved => f.write_str("proved"),
            Self::Refuted => f.write_str("refuted"),
            Self::NotDerived => f.write_str("not derived"),
            Self::Consistent => f.write_str("consistent"),
            Self::Inconsistent => f.write_str("inconsistent"),
            Self::NoneFound => f.write_str("no contradiction found"),
            Self::Accepted => f.write_str("accepted"),
            Self::Refused => f.write_str("refused"),
            Self::Same => f.write_str("the same"),
            Self::Different(how) => write!(f, "different: {how}"),
            Self::ExpectedResult => f.write_str("the expected result"),
            Self::OtherResult(how) => write!(f, "another result: {how}"),
            Self::Member => f.write_str("in the profile"),
            Self::NotMember => f.write_str("not in the profile"),
            Self::Conforms => f.write_str("the data conforms"),
            Self::DoesNotConform => f.write_str("the data doesn't conform"),
            Self::ExpectedReport { .. } => f.write_str("the expected report"),
            Self::Failure(why) => write!(f, "it can't be used: {why}"),
            Self::NotDecided(why) => write!(f, "not decided: {why}"),
            Self::Unsupported(why) => write!(f, "not supported: {why}"),
            Self::Error(error) => write!(f, "error: {error}"),
            Self::Crash(what) => write!(f, "crash: {what}"),
            Self::TimeLimit(limit) => {
                write!(f, "no answer after {} s", limit.as_secs_f64())
            },
        }
    }
}

/// An error of a product.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{kind}: {message}")]
pub struct ProductError {
    /// The kind of error.
    pub kind:    ProductErrorKind,
    /// What the product says about it.
    pub message: String,
}

/// The kind of an error of a product.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ProductErrorKind {
    /// A document that the product must read is wrong in its eyes. In a check
    /// on reading, the answer is [`Answer::Refused`] instead.
    Syntax,
    /// The product met a limit of its own.
    Limit,
    /// Anything else.
    Internal,
    /// The process did not follow the protocol. This is often a mistake in
    /// the worker and not in the product.
    Protocol,
}

impl fmt::Display for ProductErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Syntax => "syntax",
            Self::Limit => "limit",
            Self::Internal => "internal",
            Self::Protocol => "protocol",
        })
    }
}
