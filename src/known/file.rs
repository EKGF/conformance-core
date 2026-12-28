//! The file of known failures.

use {
    crate::{
        index::{CheckId, IriText},
        judge::Failure,
    },
    serde::Deserialize,
    std::{
        collections::BTreeMap,
        io,
        path::{Path, PathBuf},
    },
};

/// A check that a product is known to fail, and how.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KnownFailure {
    /// The check.
    pub check:  CheckId,
    /// The way in which it fails.
    pub result: Failure,
    /// Why it fails.
    pub reason: String,
    /// Where to read more.
    pub link:   Option<IriText>,
}

/// The known failures of a product for one selection of checks.
///
/// These checks still run. The run fails when one of them passes, fails in
/// another way, or does not exist.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KnownFailures(BTreeMap<CheckId, KnownFailure>);

/// Why a list of known failures can't be used.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum KnownFailuresError {
    /// The file can't be read.
    #[error("the known failures in {path} can't be read: {error}")]
    File {
        /// The file.
        path:  PathBuf,
        /// What went wrong.
        error: io::Error,
    },
    /// The file is not TOML, or it has an unknown field or a wrong value.
    #[error("the known failures are not valid: {0}")]
    Invalid(#[from] toml::de::Error),
    /// Two entries are about the same check.
    #[error("check {0} is twice in the known failures")]
    Twice(CheckId),
    /// An entry without a reason is of no use later.
    #[error("the known failure of check {0} has no reason")]
    NoReason(CheckId),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    failure: Vec<KnownFailure>,
}

impl KnownFailures {
    /// Reads the list from a file.
    ///
    /// # Errors
    /// When the file can't be read or is not valid.
    pub async fn open(
        path: impl AsRef<Path>,
    ) -> Result<Self, KnownFailuresError> {
        let path = path.as_ref();
        match tokio::fs::read_to_string(path).await {
            Ok(text) => Self::from_toml(&text),
            Err(error) => {
                Err(KnownFailuresError::File { path: path.to_owned(), error })
            },
        }
    }

    /// Reads the list from TOML.
    ///
    /// # Errors
    /// When the text is not valid.
    pub fn from_toml(text: &str) -> Result<Self, KnownFailuresError> {
        let file: File = toml::from_str(text)?;
        let mut all = BTreeMap::new();
        for failure in file.failure {
            if failure.reason.trim().is_empty() {
                return Err(KnownFailuresError::NoReason(failure.check));
            }
            let check = failure.check.clone();
            if all.insert(check.clone(), failure).is_some() {
                return Err(KnownFailuresError::Twice(check));
            }
        }
        Ok(Self(all))
    }

    /// The entry for a check.
    #[must_use]
    pub fn get(&self, check: &CheckId) -> Option<&KnownFailure> {
        self.0.get(check)
    }

    /// All entries, sorted by check.
    pub fn iter(&self) -> impl Iterator<Item = &KnownFailure> {
        self.0.values()
    }
}
