//! Errors of the reader of facts.

use {crate::index::IriText, std::io};

/// Why a document is not N-Triples or N-Quads.
#[derive(Debug, thiserror::Error)]
#[error("line {line}: {kind}")]
pub struct ReadError {
    /// The line, counted from 1.
    pub line: u64,
    /// What is wrong.
    pub kind: ReadErrorKind,
}

/// What is wrong in a line.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ReadErrorKind {
    /// The source can't be read.
    #[error("the source can't be read: {0}")]
    Source(#[from] io::Error),
    /// The line is not UTF-8.
    #[error("the line is not UTF-8")]
    NotUtf8,
    /// The line is too long.
    #[error("the line has more than {limit} bytes")]
    LineTooLong {
        /// The longest line that is read.
        limit: usize,
    },
    /// Triple terms are nested too deeply.
    #[error("triple terms are nested more than {limit} deep")]
    TooDeep {
        /// The deepest nesting that is read.
        limit: usize,
    },
    /// Something else was expected.
    #[error("expected {expected} at character {column}")]
    Expected {
        /// What was expected.
        expected: &'static str,
        /// The place in the line, counted from 1.
        column:   usize,
    },
    /// An IRI is relative or has a character that is not allowed.
    #[error("<{0}> is not an absolute IRI")]
    Iri(String),
    /// An escape does not stand for a character.
    #[error("the escape at character {column} does not stand for a character")]
    Escape {
        /// The place in the line, counted from 1.
        column: usize,
    },
    /// A language tag or a direction is wrong.
    #[error("{0:?} is not a language tag, or has a wrong direction")]
    Language(String),
    /// A literal has the datatype of texts with a language, but no language.
    #[error("a literal with the datatype <{0}> needs a language tag")]
    LanguageMissing(String),
    /// The document uses something of RDF 1.2, but is read as RDF 1.1.
    #[error("{0} are not in RDF 1.1")]
    NotInRdf11(&'static str),
}

impl ReadErrorKind {
    /// Whether a limit of this reader was met, so nothing is said about the
    /// document.
    #[must_use]
    pub const fn is_limit(&self) -> bool {
        matches!(
            self,
            Self::LineTooLong { .. } | Self::TooDeep { .. }
        )
    }
}

/// Why a term can't be made.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum TermError {
    /// A literal has the datatype of texts with a language, but no language.
    #[error("a literal with the datatype <{0}> needs a language tag")]
    LanguageMissing(IriText),
    /// Triple terms are nested too deeply.
    #[error("triple terms are nested more than {limit} deep")]
    TooDeep {
        /// The deepest nesting.
        limit: usize,
    },
}

impl From<TermError> for ReadErrorKind {
    fn from(error: TermError) -> Self {
        match error {
            TermError::LanguageMissing(datatype) => {
                Self::LanguageMissing(datatype.into())
            },
            TermError::TooDeep { limit } => Self::TooDeep { limit },
        }
    }
}
