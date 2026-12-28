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
    /// Closure, sameness, writing: the content is the same.
    Same,
    /// Closure, sameness, writing, reading: the content differs, and how.
    Different(String),
    /// Membership: each document is in the profile.
    Member,
    /// Membership: at least one document is not in the profile.
    NotMember,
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
            Self::Member => f.write_str("in the profile"),
            Self::NotMember => f.write_str("not in the profile"),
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
