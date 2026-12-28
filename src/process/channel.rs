//! Lines from the process, and the end of its stderr.

use {
    super::ProcessError,
    std::{
        collections::VecDeque,
        io,
        sync::{Arc, Mutex, PoisonError},
        time::Duration,
    },
    tokio::{
        io::{AsyncBufReadExt, AsyncReadExt, BufReader},
        process::{ChildStderr, ChildStdout},
        task::JoinHandle,
    },
};

/// The longest line that is read. Facts go through a file, so lines are short.
const MAX_LINE: usize = 1024 * 1024;
/// How much of the end of stderr is kept.
const STDERR_KEPT: usize = 4 * 1024;
/// How long to wait for the last words of a process that ended.
const LAST_WORDS: Duration = Duration::from_millis(500);

/// The lines that the process writes.
#[derive(Debug)]
pub(super) struct Lines(BufReader<ChildStdout>);

impl Lines {
    pub(super) fn new(stdout: ChildStdout) -> Self {
        Self(BufReader::new(stdout))
    }

    /// The next line without its end, or none when the process closed the
    /// channel.
    pub(super) async fn next(
        &mut self,
    ) -> Result<Option<Vec<u8>>, ProcessError> {
        let mut line = Vec::new();
        loop {
            let buffer = self.0.fill_buf().await?;
            if buffer.is_empty() {
                return Ok(None);
            }
            let end = buffer.iter().position(|b| *b == b'\n');
            let part = &buffer[..end.unwrap_or(buffer.len())];
            if line.len() + part.len() > MAX_LINE {
                return Err(ProcessError::LineTooLong { limit: MAX_LINE });
            }
            line.extend_from_slice(part);
            let used = part.len() + usize::from(end.is_some());
            self.0.consume(used);
            if end.is_some() {
                return Ok(Some(line));
            }
        }
    }

    /// What was read after the last line, without waiting.
    pub(super) fn rest(&self) -> &[u8] { self.0.buffer() }

    /// Whether nothing waits to be read and the channel is open.
    pub(super) async fn is_quiet(&mut self) -> bool {
        // The time is over at once, but the channel is looked at first.
        tokio::time::timeout(Duration::ZERO, self.0.fill_buf())
            .await
            .is_err()
    }
}

/// Reads stderr all the time, so that the process never has to wait, and keeps
/// the end.
#[derive(Debug)]
pub(super) struct ErrorOutput {
    end:    Arc<Mutex<VecDeque<u8>>>,
    reader: JoinHandle<io::Result<()>>,
}

impl ErrorOutput {
    pub(super) fn new(mut stderr: ChildStderr) -> Self {
        let end = Arc::new(Mutex::new(VecDeque::new()));
        let kept = Arc::clone(&end);
        let reader = tokio::spawn(async move {
            let mut buffer = vec![0; STDERR_KEPT];
            loop {
                let count = stderr.read(&mut buffer).await?;
                if count == 0 {
                    return Ok(());
                }
                let mut kept =
                    kept.lock().unwrap_or_else(PoisonError::into_inner);
                kept.extend(&buffer[..count]);
                let surplus = kept.len().saturating_sub(STDERR_KEPT);
                kept.drain(..surplus);
            }
        });
        Self { end, reader }
    }

    /// The end of the output, ready to be added to a message.
    pub(super) async fn last_words(&mut self) -> String {
        // Another process can hold stderr open, so the wait is short, whatever
        // comes of it.
        let _ = tokio::time::timeout(LAST_WORDS, &mut self.reader).await;
        let kept = self.end.lock().unwrap_or_else(PoisonError::into_inner);
        let bytes: Vec<u8> = kept.iter().copied().collect();
        let text = String::from_utf8_lossy(&bytes);
        let text = text.trim();
        if text.is_empty() {
            String::new()
        } else {
            format!("\nstderr: {text}")
        }
    }
}

impl Drop for ErrorOutput {
    fn drop(&mut self) { self.reader.abort(); }
}
