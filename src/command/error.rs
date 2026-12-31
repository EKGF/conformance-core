//! Why the command can't do its work.

use {
    crate::{
        index::CheckId,
        known::KnownFailuresError,
        runner::{ExpectedResultsError, RunnerError},
        suite::SuiteError,
        text::ValueError,
    },
    std::io,
};

#[derive(Debug, thiserror::Error)]
pub(super) enum CommandError {
    #[error(transparent)]
    Suite(#[from] SuiteError),
    #[error(transparent)]
    KnownFailures(#[from] KnownFailuresError),
    #[error(transparent)]
    ExpectedResults(#[from] ExpectedResultsError),
    #[error(transparent)]
    Runner(#[from] RunnerError),
    #[error(transparent)]
    Name(#[from] ValueError),
    #[error("no worker is given")]
    NoWorker,
    #[error("check {0} is not selected")]
    NotSelected(CheckId),
    #[error("stdin or stdout failed: {0}")]
    Channel(#[from] io::Error),
    #[error("a result can't be written: {0}")]
    Json(#[from] serde_json::Error),
    #[error("a thread failed: {0}")]
    Thread(#[from] tokio::task::JoinError),
}
