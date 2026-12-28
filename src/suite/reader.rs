//! The content of a document as a stream.

use {
    sha2::{Digest, Sha256},
    std::{
        borrow::Cow,
        fmt::Write as _,
        io::{self, Cursor},
        pin::Pin,
        task::{Context, Poll},
    },
    tokio::{
        fs::File,
        io::{AsyncRead, AsyncReadExt, AsyncSeekExt, ReadBuf},
    },
};

/// The content of a document, read piece by piece.
///
/// Its checksum was already compared with the index.
#[derive(Debug)]
pub struct DocumentReader(Content);

#[derive(Debug)]
enum Content {
    File(File),
    Bytes(Cursor<Cow<'static, [u8]>>),
}

impl DocumentReader {
    pub(super) fn from_file(file: File) -> Self { Self(Content::File(file)) }

    pub(super) fn from_bytes(bytes: Cow<'static, [u8]>) -> Self {
        Self(Content::Bytes(Cursor::new(bytes)))
    }

    /// Reads all of the content for its checksum and goes back to the start.
    pub(super) async fn sha256(&mut self) -> io::Result<String> {
        let mut hash = Sha256::new();
        let mut buffer = vec![0; 64 * 1024];
        loop {
            let count = self.read(&mut buffer).await?;
            if count == 0 {
                break;
            }
            hash.update(&buffer[..count]);
        }
        match &mut self.0 {
            Content::File(file) => {
                file.rewind().await?;
            },
            Content::Bytes(bytes) => bytes.set_position(0),
        }
        Ok(hash.finalize().iter().fold(
            String::with_capacity(64),
            |mut text, byte| {
                // Writing to a String can't fail.
                let _ = write!(text, "{byte:02x}");
                text
            },
        ))
    }
}

impl AsyncRead for DocumentReader {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match &mut self.get_mut().0 {
            Content::File(file) => Pin::new(file).poll_read(cx, buf),
            Content::Bytes(bytes) => {
                let position =
                    usize::try_from(bytes.position()).unwrap_or(usize::MAX);
                let rest = bytes.get_ref().get(position..).unwrap_or_default();
                let count = rest.len().min(buf.remaining());
                buf.put_slice(&rest[..count]);
                bytes.set_position(bytes.position() + count as u64);
                Poll::Ready(Ok(()))
            },
        }
    }
}
