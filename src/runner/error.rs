//! Why a run can't start or can't be finished.

use {
    crate::index::CheckId,
    std::{io, path::PathBuf},
};

/// Why a run can't start or can't be finished. A check that fails is not an
/// error of the run.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum RunnerError {
    /// Nothing was selected at all.
    #[error("nothing is selected")]
    NoSelection,
    /// A selection has no checks. Often a name is misspelled.
    #[error("the selection {0} has no checks")]
    EmptySelection(String),
    /// Two selections would give tests with the same names.
    #[error("the selection {0} is there twice")]
    SelectionTwice(String),
    /// A known failure is about a check that the suite does not have.
    #[error("the known failures name check {0}, which is not in the suite")]
    UnknownCheck(CheckId),
    /// A known failure is about a check that this selection does not run.
    #[error(
        "the known failures name check {check}, which is not in the selection \
         {selection}"
    )]
    NotSelected {
        /// The check.
        check:     CheckId,
        /// The selection.
        selection: String,
    },
    /// A known failure is about a check that is wrong itself, and so can't
    /// fail.
    #[error(
        "the known failures name check {0}, which has an erratum and so can't \
         fail"
    )]
    KnownErratum(CheckId),
    /// The product did not say what it is, so there can be no report.
    #[error("no report: the product gave no name and version")]
    NoIdentity,
    /// A report can't be written.
    #[error("the report {path} can't be written: {error}")]
    Report {
        /// The file.
        path:  PathBuf,
        /// What went wrong.
        error: io::Error,
    },
    /// A thread of the runner can't be started or ended early.
    #[error("a thread of the runner failed: {0}")]
    Thread(String),
}
