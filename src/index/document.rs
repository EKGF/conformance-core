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

/// How a document was made from another document of the same case.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Conversion {
    /// The original document.
    pub document: DocumentName,
    /// The program that made the conversion.
    pub tool:     String,
    /// The version of that program.
    pub version:  String,
}

/// A document that other documents of the case import by its IRI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Import {
    /// The IRI in the import statement.
    pub iri:      IriText,
    /// The document with the imported content.
    pub document: DocumentName,
}
