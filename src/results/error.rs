//! Why a result can't be read.

use crate::rdf::ComparisonError;

/// Why a result can't be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum FormatError {
    /// It can be right, but it is too large.
    #[error(transparent)]
    Limit(#[from] ComparisonError),
    /// It breaks the rules of its format.
    #[error("{0}")]
    Wrong(String),
}

impl FormatError {
    pub(super) fn wrong(what: impl Into<String>) -> Self {
        Self::Wrong(what.into())
    }

    /// The same mistake, with the line where it is.
    pub(super) fn at_line(self, line: usize) -> Self {
        match self {
            Self::Wrong(what) => Self::Wrong(format!("line {line}: {what}")),
            limit @ Self::Limit(_) => limit,
        }
    }
}
