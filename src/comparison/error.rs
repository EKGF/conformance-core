//! Why a result can't be compared.

use crate::rdf::{ComparisonError, Term};

/// Why a result can't be compared.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum ResultError {
    /// The comparison met its limit.
    #[error(transparent)]
    Limit(#[from] ComparisonError),
    /// The paths of a report are too long together.
    #[error("the paths of the report have more than {0} characters together")]
    LongPaths(usize),
    /// Not exactly one node of the type `sh:ValidationReport`.
    #[error("the report has {0} nodes of the type sh:ValidationReport, not 1")]
    Reports(usize),
    /// `sh:conforms` is missing, is there twice or is no boolean.
    #[error("the report needs one sh:conforms with an xsd:boolean")]
    Conforms,
    /// A result that is a literal or a triple.
    #[error("{0} can't be a result")]
    NoResult(Term),
    /// A blank node or literal that is no path.
    #[error("{0} in sh:resultPath is no path")]
    NoPath(Term),
    /// A path that contains itself.
    #[error("the path {0} contains itself")]
    EndlessPath(Term),
    /// Paths inside paths.
    #[error("a path has more than {0} levels")]
    DeepPath(usize),
    /// A list of nodes that breaks the form.
    #[error(
        "the nodes must be the values of rdf:_1, rdf:_2 and so on, all of one \
         subject"
    )]
    Nodes,
}

impl ResultError {
    /// Whether the result can be right, but takes too much to compare.
    pub(crate) const fn is_limit(&self) -> bool {
        matches!(
            self,
            Self::Limit(_) | Self::LongPaths(_) | Self::DeepPath(_)
        )
    }
}
