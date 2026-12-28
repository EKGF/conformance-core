//! Cases.

use {
    super::{CaseId, CaseName, Check, Document, DocumentName, Import, IriText},
    serde::{Deserialize, Serialize},
};

/// A set of documents with one id, and the checks on them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Case {
    /// The id of the case.
    pub id:        CaseId,
    /// The exact name in the source. The id is made from it, and is safe as
    /// the name of a file.
    pub name:      CaseName,
    /// The IRI that the source gives to this case.
    #[serde(deserialize_with = "super::nullable")]
    #[cfg_attr(test, schemars(with = "super::nullable::Nullable<IriText>"))]
    pub iri:       Option<IriText>,
    /// A title for people.
    pub title:     String,
    /// Who made or approved the case.
    pub origin:    Origin,
    /// The files of the case.
    pub documents: Vec<Document>,
    /// The documents that others import.
    pub imports:   Vec<Import>,
    /// The questions about the documents.
    pub checks:    Vec<Check>,
}

impl Case {
    /// The document with this name.
    #[must_use]
    pub fn document(&self, name: &DocumentName) -> Option<&Document> {
        self.documents
            .iter()
            .find(|document| document.name == *name)
    }

    /// Whether the document is the expected result of a check in this case. It
    /// holds a right answer then, whatever it is made from.
    #[must_use]
    pub fn is_expected(&self, name: &DocumentName) -> bool {
        self.checks
            .iter()
            .filter_map(|check| check.question.expected())
            .any(|(expected, _)| expected == name)
    }

    /// The documents that hold the same as `name` in another syntax, as our
    /// conversions. What a check expects is never one of them: neither a
    /// result nor the goal of a closure.
    pub(crate) fn versions<'c, 'n>(
        &'c self,
        name: &'n DocumentName,
    ) -> impl Iterator<Item = &'c Document> + use<'c, 'n> {
        self.documents
            .iter()
            .filter(|document| document.is_version_of(name))
            .filter(|document| {
                !self.is_expected(&document.name) &&
                    !self.checks.iter().any(|check| {
                        check.question.is_closure_of(&document.name)
                    })
            })
    }

    /// The content of `name` in N-Triples or N-Quads, if the case has it:
    /// the document itself, or our conversion of it.
    #[must_use]
    pub fn as_facts(&self, name: &DocumentName) -> Option<&Document> {
        let readable =
            |document: &&Document| document.media_type.is_line_based_rdf();
        self.document(name)
            .filter(readable)
            .or_else(|| self.versions(name).find(readable))
    }
}

/// Who made or approved a case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Origin {
    /// Approved by a working group of the W3C.
    W3cApproved,
    /// From a draft of the W3C. The source of the suite names the version.
    W3cDraft,
    /// Made for this suite.
    Own,
    /// Recorded from a product.
    Product,
}
