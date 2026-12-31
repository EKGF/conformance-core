//! The file with the expected results.

use {
    crate::{index::CheckKind, judge::Grade},
    serde::{Deserialize, Deserializer, de},
    std::{
        io,
        num::NonZeroUsize,
        path::{Path, PathBuf},
    },
};

/// How many checks should have which result, from a file. It belongs to the
/// product, not to the suite.
///
/// ```toml
/// [[expected]]
/// kind = "entails"
/// result = "passed"
/// checks = 3
/// ```
///
/// Give it to
/// [`Selection::expected_results`](super::Selection::expected_results).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedResults(Vec<(CheckKind, Grade, usize)>);

/// Why a list of expected results can't be used.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ExpectedResultsError {
    /// The file can't be read.
    #[error("the expected results in {path} can't be read: {error}")]
    File {
        /// The file.
        path:  PathBuf,
        /// What went wrong.
        error: io::Error,
    },
    /// The file is not TOML, or it has an unknown field or a wrong value.
    #[error("the expected results are not valid: {0}")]
    Invalid(#[from] toml::de::Error),
    /// Two entries are about the same results.
    #[error(
        "the result \"{result}\" for {kind} is twice in the expected results"
    )]
    Twice {
        /// The kind of check.
        kind:   CheckKind,
        /// The result, as the file writes it.
        result: &'static str,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    // Without it, an empty file would forbid every result.
    expected: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    kind:   CheckKind,
    #[serde(deserialize_with = "result")]
    result: Grade,
    checks: NonZeroUsize,
}

/// A failure is not among them: only the list of known failures excuses one.
fn result<'de, D: Deserializer<'de>>(text: D) -> Result<Grade, D::Error> {
    let name = String::deserialize(text)?;
    let found = Grade::NO_FAILURE.into_iter().find(|g| g.name() == name);
    found.ok_or_else(|| {
        let names = Grade::NO_FAILURE.map(Grade::name).join(", ");
        de::Error::custom(format!("the results are {names}, and not {name}"))
    })
}

impl ExpectedResults {
    /// Reads the list from a file.
    ///
    /// # Errors
    /// When the file can't be read or is not valid.
    pub async fn open(
        path: impl AsRef<Path>,
    ) -> Result<Self, ExpectedResultsError> {
        let path = path.as_ref();
        match tokio::fs::read_to_string(path).await {
            Ok(text) => Self::from_toml(&text),
            Err(error) => {
                Err(ExpectedResultsError::File { path: path.to_owned(), error })
            },
        }
    }

    /// Reads the list from TOML.
    ///
    /// # Errors
    /// When the text is not valid.
    pub fn from_toml(text: &str) -> Result<Self, ExpectedResultsError> {
        let file: File = toml::from_str(text)?;
        let mut all: Vec<(CheckKind, Grade, usize)> = Vec::new();
        for Entry { kind, result, checks } in file.expected {
            if all.iter().any(|(k, g, _)| (*k, *g) == (kind, result)) {
                let result = result.name();
                return Err(ExpectedResultsError::Twice { kind, result });
            }
            all.push((kind, result, checks.get()));
        }
        Ok(Self(all))
    }
}

impl IntoIterator for ExpectedResults {
    type IntoIter = std::vec::IntoIter<Self::Item>;
    type Item = (CheckKind, Grade, usize);

    fn into_iter(self) -> Self::IntoIter { self.0.into_iter() }
}
