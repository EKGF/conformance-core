//! Documents as a product gets them.

use {
    crate::{
        index::{Document, Encoding, IriText, MediaType},
        suite::{DocumentReader, Suite, SuiteError},
    },
    std::sync::Arc,
};

/// A document that a product reads. It does not tell from which case it is.
#[derive(Debug, Clone)]
pub struct Input {
    suite:    Suite,
    document: Arc<Document>,
}

impl Input {
    pub(super) fn new(suite: &Suite, document: &Document) -> Self {
        Self {
            suite:    suite.clone(),
            document: Arc::new(document.clone()),
        }
    }

    /// The syntax.
    #[must_use]
    pub fn media_type(&self) -> &MediaType { &self.document.media_type }

    /// The address that relative IRIs start from.
    #[must_use]
    pub fn base(&self) -> Option<&IriText> { self.document.base.as_ref() }

    /// The encoding that the document names itself. The content is always
    /// UTF-8.
    #[must_use]
    pub fn declared_encoding(&self) -> Option<&Encoding> {
        self.document.declared_encoding.as_ref()
    }

    /// The content from the start, after a look at its checksum.
    ///
    /// # Errors
    /// When the suite is damaged.
    pub async fn open(&self) -> Result<DocumentReader, SuiteError> {
        self.suite.open(&self.document).await
    }

    /// Whether both are the same document. Both have to come from the same
    /// question.
    ///
    /// Read the same document only once: then its blank nodes stay the same.
    /// With another base, the same file is another document, as it can say
    /// something else.
    ///
    /// ```
    /// use conformance_core::product::{Asked, Question};
    ///
    /// /// Whether the shapes are in the data itself.
    /// fn has_its_own_shapes(question: &Question) -> bool {
    ///     match &question.asked {
    ///         Asked::Validation { data, shapes, .. } => data.is_same(shapes),
    ///         _ => false,
    ///     }
    /// }
    /// ```
    #[must_use]
    pub fn is_same(&self, other: &Self) -> bool {
        self.document.path == other.document.path &&
            self.document.base == other.document.base
    }

    pub(crate) fn document(&self) -> &Document { &self.document }
}

/// A document that others import.
#[derive(Debug, Clone)]
pub struct ImportedInput {
    /// The IRI in the import statement.
    pub iri:   IriText,
    /// The imported document.
    pub input: Input,
}
