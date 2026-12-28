//! Documents as a product gets them.

use crate::index::{Document, Encoding, IriText, MediaType};
use crate::suite::{DocumentReader, Suite, SuiteError};

/// A document that a product reads. It does not tell from which case it is.
#[derive(Debug, Clone)]
pub struct Input {
    suite: Suite,
    document: Document,
}

impl Input {
    pub(super) fn new(suite: &Suite, document: &Document) -> Self {
        Self {
            suite: suite.clone(),
            document: document.clone(),
        }
    }

    /// The syntax.
    #[must_use]
    pub const fn media_type(&self) -> &MediaType {
        &self.document.media_type
    }

    /// The address that relative IRIs start from.
    #[must_use]
    pub const fn base(&self) -> Option<&IriText> {
        self.document.base.as_ref()
    }

    /// The encoding that the document names itself. The content is always UTF-8.
    #[must_use]
    pub const fn declared_encoding(&self) -> Option<&Encoding> {
        self.document.declared_encoding.as_ref()
    }

    /// The content from the start, after a look at its checksum.
    ///
    /// # Errors
    /// When the suite is damaged.
    pub async fn open(&self) -> Result<DocumentReader, SuiteError> {
        self.suite.open(&self.document).await
    }

    pub(crate) const fn document(&self) -> &Document {
        &self.document
    }
}

/// A document that others import.
#[derive(Debug, Clone)]
pub struct ImportedInput {
    /// The IRI in the import statement.
    pub iri: IriText,
    /// The imported document.
    pub input: Input,
}
