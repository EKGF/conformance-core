//! Errors of suites.

use {
    crate::index::{IndexError, Sha256Digest, SuitePath},
    std::{io, path::PathBuf},
};

/// Why a suite or one of its documents can't be used.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SuiteError {
    /// The index is wrong.
    #[error(transparent)]
    Index(#[from] IndexError),
    /// The folder of the suite can't be used.
    #[error("the suite in {folder} can't be opened: {error}")]
    Folder {
        /// The folder.
        folder: PathBuf,
        /// What went wrong.
        error:  io::Error,
    },
    /// The index is too large to be one.
    #[error("the index has {bytes} bytes; at most {limit} are read")]
    IndexTooLarge {
        /// The size of the file.
        bytes: u64,
        /// The largest size that is read.
        limit: u64,
    },
    /// A file is missing or can't be read.
    #[error("the file {path} can't be read: {error}")]
    File {
        /// The path in the suite.
        path:  SuitePath,
        /// What went wrong.
        error: io::Error,
    },
    /// The crate has no such file inside.
    #[error("the file {0} is not in the crate")]
    NotEmbedded(String),
    /// The path leads out of the folder of the suite, through a link.
    #[error("the file {0} is a link to a place outside the suite")]
    Outside(SuitePath),
    /// The path names something else than a file.
    #[error("{0} is not a regular file")]
    NotAFile(SuitePath),
    /// The expected facts can't be used.
    #[error("the expected facts in {path} can't be used: {why}")]
    Facts {
        /// The path in the suite.
        path: SuitePath,
        /// What is wrong.
        why:  String,
    },
    /// The content is not what the index says.
    #[error(
        "the file {path} has the checksum {found}, but the index says \
         {expected}"
    )]
    Checksum {
        /// The path in the suite.
        path:     SuitePath,
        /// The checksum in the index.
        expected: Sha256Digest,
        /// The checksum of the file.
        found:    String,
    },
}
