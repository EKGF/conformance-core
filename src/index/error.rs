//! Errors of the index.

use super::{
    CaseId,
    CheckId,
    DocumentName,
    ErratumId,
    FormatVersion,
    SuitePath,
};

/// Why an index can't be used.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum IndexError {
    /// The file is not JSON, or it has an unknown field, an unknown kind or a
    /// wrong value.
    #[error("the index is not valid: {0}")]
    Invalid(#[from] serde_json::Error),
    /// The file has another format number than this crate reads.
    #[error(
        "the index has format {found}, but this version reads up to format {supported}",
        supported = FormatVersion::SUPPORTED
    )]
    UnsupportedFormat {
        /// The number in the file.
        found: u32,
    },
    /// The parts of the index don't fit together.
    #[error("the index has a mistake: {0}")]
    Mistake(#[from] Mistake),
}

/// A place where the parts of an index don't fit together.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Mistake {
    /// The cases are not sorted by id.
    #[error("case {after} must come before case {before}")]
    NotSorted {
        /// The first of the two cases in the file.
        before: CaseId,
        /// The case that follows it.
        after:  CaseId,
    },
    /// Two cases have the same id, or ids that differ only in capitals.
    #[error("the id of case {0} is used twice (capitals don't count)")]
    CaseTwice(CaseId),
    /// Two checks have the same id, or ids that differ only in capitals.
    #[error("the id of check {0} is used twice (capitals don't count)")]
    CheckTwice(CheckId),
    /// The id of a check does not start with the id of its case.
    #[error(
        "check {check} is in case {case}, so its id must start with \
         \"{case}/\""
    )]
    CheckOutsideCase {
        /// The check.
        check: CheckId,
        /// The case that it is in.
        case:  CaseId,
    },
    /// Two documents of a case have the same name.
    #[error("case {case} has two documents with the name {document}")]
    DocumentTwice {
        /// The case.
        case:     CaseId,
        /// The name.
        document: DocumentName,
    },
    /// Something refers to a document that the case does not have.
    #[error("case {case} has no document {document}")]
    NoSuchDocument {
        /// The case.
        case:     CaseId,
        /// The missing document.
        document: DocumentName,
    },
    /// A conversion names itself as its original, or another conversion of
    /// ours.
    #[error(
        "case {case}: {document} must be derived from an original document"
    )]
    NotDerivedFromOriginal {
        /// The case.
        case:     CaseId,
        /// The conversion.
        document: DocumentName,
    },
    /// A check names one document twice, or asks about no document.
    #[error("check {0} names a document twice, or names none")]
    DocumentsOfCheck(CheckId),
    /// An import IRI occurs twice in a case.
    #[error("case {case} has two documents for the import <{iri}>")]
    ImportTwice {
        /// The case.
        case: CaseId,
        /// The IRI.
        iri:  super::IriText,
    },
    /// An import has neither a document nor a reason why it has none, or it has
    /// both.
    #[error(
        "case {case}: the import <{iri}> needs either a document or a reason \
         why it has none"
    )]
    ImportReason {
        /// The case.
        case: CaseId,
        /// The IRI.
        iri:  super::IriText,
    },
    /// A check compares by value, but doesn't say why.
    #[error("check {0} must say why it compares by value")]
    ByValueReason(CheckId),
    /// An import names a document that holds a right answer.
    #[error("case {case} imports {document}, which holds a right answer")]
    ImportOfPart {
        /// The case.
        case:     CaseId,
        /// The document.
        document: DocumentName,
    },
    /// A check asks about a document that holds the right answer.
    #[error(
        "check {check} gives the product {document}, which holds a right \
         answer"
    )]
    AnswerInQuestion {
        /// The check.
        check:    CheckId,
        /// The document.
        document: DocumentName,
    },
    /// The document with the expected result of a check can't be that.
    #[error(
        "check {check}: {document} can't be the expected result. That must be \
         N-Triples or N-Quads, or CSV when CSV is asked for, and must hold \
         the right part"
    )]
    ExpectedResult {
        /// The check.
        check:    CheckId,
        /// The document.
        document: DocumentName,
    },
    /// The parts of a query or an update don't fit together.
    #[error("check {check}: {why}")]
    Statement {
        /// The check.
        check: CheckId,
        /// What is wrong.
        why:   &'static str,
    },
    /// The severities or the scope of a check are not sorted, or one is there
    /// twice.
    #[error(
        "check {0}: the disallowed severities and the names in the scope must \
         be sorted, each only once"
    )]
    ListNotSorted(CheckId),
    /// A check names a profile or a semantics twice, or an erratum.
    #[error("check {0} names a profile, a semantics or an erratum twice")]
    LabelTwice(CheckId),
    /// The recognized datatypes of a check are not sorted, or one is there
    /// twice.
    #[error(
        "check {0}: the recognized datatypes must be sorted, each only once"
    )]
    DatatypesNotSorted(CheckId),
    /// A check has recognized datatypes, but its kind has no premise.
    #[error(
        "check {0}: only a check with a premise can have recognized datatypes"
    )]
    DatatypesWithoutPremise(CheckId),
    /// A check belongs to no profile, so no run would ever select it.
    #[error("check {0} belongs to no profile")]
    NoProfile(CheckId),
    /// Two paths differ only in capitals, which some file systems can't keep
    /// apart.
    #[error("the paths {first} and {second} differ only in capitals")]
    PathsDifferInCase {
        /// The first path.
        first:  SuitePath,
        /// The second path.
        second: SuitePath,
    },
    /// A check refers to an erratum that is not in the index.
    #[error(
        "check {check} refers to erratum {erratum}, which is not in the index"
    )]
    NoSuchErratum {
        /// The check.
        check:   CheckId,
        /// The missing erratum.
        erratum: ErratumId,
    },
    /// A check has a corrected kind, but no erratum or not the opposite kind.
    #[error(
        "check {0}: a corrected kind needs an erratum, and must be the \
         opposite of the kind"
    )]
    Corrected(CheckId),
    /// Two errata have the same id.
    #[error("the id of erratum {0} is used twice")]
    ErratumTwice(ErratumId),
}
