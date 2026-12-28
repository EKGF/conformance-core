//! Lines of a stream, with a limit on their length.

use {
    super::ReadErrorKind,
    tokio::io::{AsyncBufReadExt, AsyncRead, BufReader},
};

/// Reads one line at a time. A line ends with LF, CR or both.
#[derive(Debug)]
pub(super) struct Lines<R> {
    source:   BufReader<R>,
    line:     Vec<u8>,
    limit:    usize,
    number:   u64,
    /// The last line ended with CR, so an LF that follows belongs to it.
    after_cr: bool,
}

impl<R: AsyncRead + Unpin> Lines<R> {
    pub(super) fn new(source: R, limit: usize) -> Self {
        let source = BufReader::new(source);
        Self {
            source,
            line: Vec::new(),
            limit,
            number: 0,
            after_cr: false,
        }
    }

    /// The number of the line that was read last, or is being read.
    pub(super) const fn number(&self) -> u64 { self.number }

    /// The next line without its end, or none at the end of the stream.
    pub(super) async fn next(&mut self) -> Result<Option<&str>, ReadErrorKind> {
        self.line.clear();
        self.number += 1;
        loop {
            let buffer = self.source.fill_buf().await?;
            if self.after_cr && buffer.first() == Some(&b'\n') {
                self.after_cr = false;
                self.source.consume(1);
                continue;
            }
            if buffer.is_empty() {
                if self.line.is_empty() {
                    return Ok(None);
                }
                break;
            }
            self.after_cr = false;
            let end = buffer.iter().position(|b| matches!(b, b'\n' | b'\r'));
            let part = &buffer[..end.unwrap_or(buffer.len())];
            if self.line.len() + part.len() > self.limit {
                return Err(ReadErrorKind::LineTooLong { limit: self.limit });
            }
            self.line.extend_from_slice(part);
            let used = part.len();
            if let Some(end) = end {
                self.after_cr = buffer[end] == b'\r';
                self.source.consume(used + 1);
                break;
            }
            self.source.consume(used);
        }
        std::str::from_utf8(&self.line)
            .map(Some)
            .map_err(|_| ReadErrorKind::NotUtf8)
    }
}
