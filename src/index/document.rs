//! Documents of a case.

use {
    super::{
        DocumentName,
        Encoding,
        IriText,
        MediaType,
        Sha256Digest,
        SuitePath,
    },
    serde::{Deserialize, Serialize},
};

/// One file of a case.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Document {
    /// The name of the document inside its case.
    pub name:              DocumentName,
    /// Where the file is.
    pub path:              SuitePath,
    /// The syntax of the file.
    pub media_type:        MediaType,
    /// The address that the document was published at, for relative IRIs.
    #[serde(deserialize_with = "super::nullable")]
    #[cfg_attr(test, schemars(with = "super::nullable::Nullable<IriText>"))]
    pub base:              Option<IriText>,
    /// The encoding that the XML declaration of the file names. The file
    /// itself is UTF-8.
    #[serde(deserialize_with = "super::nullable")]
    #[cfg_attr(test, schemars(with = "super::nullable::Nullable<Encoding>"))]
    pub declared_encoding: Option<Encoding>,
    /// The checksum of the file.
    pub sha256:            Sha256Digest,
    /// How the file was made, if it is a conversion of another document.
    #[serde(deserialize_with = "super::nullable")]
    #[cfg_attr(test, schemars(with = "super::nullable::Nullable<Conversion>"))]
    pub derived_from:      Option<Conversion>,
}

impl Document {
    /// Whether this is the whole content of `name` in another syntax.
    pub(crate) fn is_version_of(&self, name: &DocumentName) -> bool {
        self.derived_from
            .as_ref()
            .is_some_and(|from| from.part.is_none() && from.document == *name)
    }

    /// The part of another document that this one holds, if it is a part.
    pub(crate) fn part(&self) -> Option<DocumentPart> {
        self.derived_from.as_ref().and_then(|from| from.part)
    }
}

/// How a document was made from another document of the same case.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Conversion {
    /// The original document.
    pub document: DocumentName,
    /// The part of the original that this document holds. Null when it is the
    /// whole document in another syntax.
    #[serde(deserialize_with = "super::nullable")]
    #[cfg_attr(
        test,
        schemars(with = "super::nullable::Nullable<DocumentPart>")
    )]
    pub part:     Option<DocumentPart>,
    /// The program that made the conversion.
    pub tool:     String,
    /// The version of that program.
    pub version:  String,
}

/// A part of a document. It holds the right answer to a check, so it is never
/// in a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum DocumentPart {
    /// The validation report that is expected.
    ExpectedReport,
    /// The facts that are expected.
    ExpectedFacts,
    /// The nodes that are expected.
    ExpectedNodes,
    /// The rows that are expected, or the yes or no.
    ExpectedSolutions,
}

/// A document that other documents of the case import by its IRI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Import {
    /// The IRI in the import statement.
    pub iri:      IriText,
    /// The document with the imported content. Null when it exists, but is not
    /// in the suite: then a product goes on without it.
    #[serde(deserialize_with = "super::nullable")]
    #[cfg_attr(
        test,
        schemars(with = "super::nullable::Nullable<DocumentName>")
    )]
    pub document: Option<DocumentName>,
    /// Why the document is not in the suite. Null when it is.
    #[serde(deserialize_with = "super::nullable")]
    #[cfg_attr(test, schemars(with = "super::nullable::Nullable<String>"))]
    pub reason:   Option<String>,
}
