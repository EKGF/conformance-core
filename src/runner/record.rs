//! The result of one check.

use crate::{
    index::{CaseName, CheckId, CheckKind, DocumentName, IriText},
    judge::{Answer, Grade},
};

/// What happened with one check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// The check.
    pub check:          CheckId,
    /// The kind of the check.
    pub kind:           CheckKind,
    /// The name of the case in its source.
    pub case_name:      CaseName,
    /// The IRI of the case, if the source has one.
    pub case_iri:       Option<IriText>,
    /// The result.
    pub result:         CheckResult,
    /// Why nobody could look whether the blank nodes of the input are the
    /// right ones in the result. None when they are, or when it doesn't
    /// matter.
    pub unchecked:      Option<String>,
    /// The check passed, but a calculated value has another spelling than the
    /// expected one, such as `2.0` for `2.00`.
    pub other_spelling: bool,
    /// Why the nodes were compared by value and datatype, and not by their
    /// text. None when the text counted, or when there were no nodes to
    /// compare.
    pub by_value:       Option<String>,
    /// The versions that were used instead of the documents that count.
    pub versions:       Vec<DocumentName>,
    /// Why the product is known to fail this check.
    pub known:          Option<String>,
    /// Why the check is wrong, if it has errata.
    pub errata:         Vec<String>,
}

/// The result of one check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckResult {
    /// The product answered, or failed to.
    Graded {
        /// What the answer is worth.
        grade:  Grade,
        /// The answer.
        answer: Answer,
        /// More about the answer, such as the facts that are missing.
        detail: Option<String>,
    },
    /// The suite is damaged, or the runner broke down. So nothing can be said
    /// about the product.
    NotJudged(String),
}

impl CheckResult {
    /// The grade, if there is one.
    #[must_use]
    pub const fn grade(&self) -> Option<Grade> {
        match self {
            Self::Graded { grade, .. } => Some(*grade),
            Self::NotJudged(_) => None,
        }
    }
}
