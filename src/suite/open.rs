//! Opening a suite and its documents.

use {
    super::{
        DocumentReader,
        SuiteError,
        source::{EmbeddedFiles, Source},
    },
    crate::index::{Document, Index},
    std::{path::Path, sync::Arc},
};

/// The largest index that is read. The index is the only file that is read as a
/// whole.
const MAX_INDEX_BYTES: u64 = 64 * 1024 * 1024;

/// An index with its documents. A clone shares the same content.
#[derive(Debug, Clone)]
pub struct Suite(Arc<Content>);

#[derive(Debug)]
struct Content {
    index:  Index,
    source: Source,
}

impl Suite {
    /// Opens the suite in a folder. Only the index is read.
    ///
    /// # Errors
    /// When the folder or its index can't be used.
    pub async fn open_folder(
        folder: impl AsRef<Path>,
    ) -> Result<Self, SuiteError> {
        let folder = folder.as_ref();
        let failed =
            |error| SuiteError::Folder { folder: folder.to_owned(), error };
        let root = tokio::fs::canonicalize(folder).await.map_err(failed)?;
        let file = root.join(Index::FILE_NAME);
        let bytes = tokio::fs::metadata(&file).await.map_err(failed)?.len();
        if bytes > MAX_INDEX_BYTES {
            return Err(SuiteError::IndexTooLarge {
                bytes,
                limit: MAX_INDEX_BYTES,
            });
        }
        let index =
            Index::from_json(&tokio::fs::read(&file).await.map_err(failed)?)?;
        Ok(Self(Arc::new(Content {
            index,
            source: Source::Folder(root),
        })))
    }

    /// Opens a suite that is embedded in a crate. Only the index is read.
    ///
    /// # Errors
    /// When the index is not there or can't be used.
    pub fn open_embedded(files: EmbeddedFiles) -> Result<Self, SuiteError> {
        let json = files(Index::FILE_NAME).ok_or_else(|| {
            SuiteError::NotEmbedded(Index::FILE_NAME.to_owned())
        })?;
        let index = Index::from_json(&json)?;
        Ok(Self(Arc::new(Content {
            index,
            source: Source::Embedded(files),
        })))
    }

    /// The index of the suite.
    #[must_use]
    pub fn index(&self) -> &Index { &self.0.index }

    /// Compares the checksum of a document and gives its content from the
    /// start.
    ///
    /// # Errors
    /// When the file can't be read or is not the one that the index means.
    pub async fn open(
        &self,
        document: &Document,
    ) -> Result<DocumentReader, SuiteError> {
        let path = &document.path;
        let mut reader = self.0.source.open(path).await?;
        let found = reader
            .sha256()
            .await
            .map_err(|error| SuiteError::File { path: path.clone(), error })?;
        if found == document.sha256.as_str() {
            Ok(reader)
        } else {
            Err(SuiteError::Checksum {
                path: path.clone(),
                expected: document.sha256.clone(),
                found,
            })
        }
    }

    /// Opens every document once. A suite calls this in its own tests.
    ///
    /// # Errors
    /// The first document that can't be opened.
    pub async fn verify(&self) -> Result<(), SuiteError> {
        for document in
            self.index().cases.iter().flat_map(|case| &case.documents)
        {
            self.open(document).await?;
        }
        Ok(())
    }
}
