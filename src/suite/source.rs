//! Where the files of a suite are.

use {
    super::{DocumentReader, SuiteError},
    crate::index::SuitePath,
    std::{
        borrow::Cow,
        io,
        path::{Path, PathBuf},
    },
};

/// Finds a file that is embedded in a crate, by its path from the folder of the
/// index.
///
/// The bytes are borrowed when they are stored as they are, and owned when
/// the crate has to unpack them first.
pub type EmbeddedFiles = fn(&str) -> Option<Cow<'static, [u8]>>;

#[derive(Debug)]
pub(super) enum Source {
    /// A folder, with links resolved.
    Folder(PathBuf),
    Embedded(EmbeddedFiles),
}

impl Source {
    /// Opens a file, without a look at its checksum.
    pub(super) async fn open(
        &self,
        path: &SuitePath,
    ) -> Result<DocumentReader, SuiteError> {
        match self {
            Self::Folder(root) => Self::open_in(root, path).await,
            Self::Embedded(files) => {
                files(path.as_str())
                    .map(DocumentReader::from_bytes)
                    .ok_or_else(|| SuiteError::NotEmbedded(path.to_string()))
            },
        }
    }

    async fn open_in(
        root: &Path,
        path: &SuitePath,
    ) -> Result<DocumentReader, SuiteError> {
        let failed =
            |error: io::Error| SuiteError::File { path: path.clone(), error };
        // The path itself can't leave the folder; a link in it can.
        let real = tokio::fs::canonicalize(root.join(path.as_str()))
            .await
            .map_err(failed)?;
        if !real.starts_with(root) {
            return Err(SuiteError::Outside(path.clone()));
        }
        // Looked at before opening: opening a pipe would wait for ever.
        if !tokio::fs::metadata(&real).await.map_err(failed)?.is_file() {
            return Err(SuiteError::NotAFile(path.clone()));
        }
        tokio::fs::File::open(&real)
            .await
            .map(DocumentReader::from_file)
            .map_err(failed)
    }
}
