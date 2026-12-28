//! One running process.

use {
    super::{
        ProcessError,
        channel::{ErrorOutput, Lines},
        message::{AnswerMessage, Hello, Request, wrong},
    },
    crate::product::Reply,
    std::{path::Path, process::Stdio, time::Duration},
    tokio::{
        io::AsyncWriteExt,
        process::{Child, ChildStdin, Command},
    },
};

/// How long a process may take to end after its channel is closed.
const END: Duration = Duration::from_secs(2);
/// How often the size of the file with facts is looked at.
const LOOK: Duration = Duration::from_millis(100);

/// A running process. When this is dropped, the process is stopped, with
/// the processes that it started itself. No other process is ever touched.
#[derive(Debug)]
pub(super) struct Session {
    child:  Child,
    /// None after the channel was closed.
    stdin:  Option<ChildStdin>,
    lines:  Lines,
    errors: ErrorOutput,
}

impl Session {
    /// Starts the process and waits for its first line.
    pub(super) async fn start(
        command: &mut Command,
        limit: Duration,
    ) -> Result<(Self, Hello), ProcessError> {
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command.kill_on_drop(true);
        // A group of its own, so that the whole group can be stopped.
        #[cfg(unix)]
        command.process_group(0);
        let mut child = command.spawn().map_err(ProcessError::Start)?;
        let (Some(stdin), Some(stdout), Some(stderr)) = (
            child.stdin.take(),
            child.stdout.take(),
            child.stderr.take(),
        ) else {
            return Err(ProcessError::Start(std::io::Error::other(
                "a channel is missing",
            )));
        };
        let (lines, errors) = (Lines::new(stdout), ErrorOutput::new(stderr));
        let mut session = Self { child, stdin: Some(stdin), lines, errors };
        if let Ok(line) =
            tokio::time::timeout(limit, session.lines.next()).await
        {
            match line? {
                Some(line) => Ok((session, Hello::parse(&line)?)),
                None => Err(session.ended().await),
            }
        } else {
            let stderr = session.errors.last_words().await;
            Err(ProcessError::SilentStart { limit, stderr })
        }
    }

    /// Whether the process is there and has said nothing that nobody asked for.
    pub(super) async fn is_ready(&mut self) -> bool {
        self.lines.is_quiet().await && matches!(self.child.try_wait(), Ok(None))
    }

    /// Asks a question. `facts` may not grow beyond `max_facts` bytes.
    pub(super) async fn ask(
        &mut self,
        request: &Request<'_>,
        max_facts: u64,
    ) -> Result<Reply, ProcessError> {
        let mut line =
            serde_json::to_vec(request).map_err(std::io::Error::other)?;
        line.push(b'\n');
        let stdin = &mut self.stdin;
        let sent = async {
            let stdin =
                stdin.as_mut().ok_or(std::io::ErrorKind::NotConnected)?;
            stdin.write_all(&line).await?;
            stdin.flush().await
        };
        if sent.await.is_err() {
            return Err(self.ended().await);
        }
        let line = tokio::select! {
            line = self.lines.next() => line?,
            error = Self::watch(&request.facts, max_facts) => return Err(error),
        };
        let Some(line) = line else {
            return Err(self.ended().await);
        };
        let reply = AnswerMessage::parse(&line, request.id)?;
        if self.lines.rest().is_empty() {
            Ok(reply)
        } else {
            Err(wrong(
                "there is more than one line for one question".to_owned(),
                self.lines.rest(),
            ))
        }
    }

    /// Returns only when the file with facts is too large.
    async fn watch(facts: &Path, limit: u64) -> ProcessError {
        loop {
            tokio::time::sleep(LOOK).await;
            // The file need not be there yet, or ever.
            if tokio::fs::metadata(facts)
                .await
                .is_ok_and(|file| file.len() > limit)
            {
                return ProcessError::TooManyFacts { limit };
            }
        }
    }

    /// The error for a process that closed its channel.
    async fn ended(&mut self) -> ProcessError {
        let status = match tokio::time::timeout(END, self.child.wait()).await {
            Ok(Ok(status)) => status.to_string(),
            Ok(Err(error)) => error.to_string(),
            Err(_) => "it closed its channel but runs on".to_owned(),
        };
        ProcessError::Ended { status, stderr: self.errors.last_words().await }
    }

    /// Closes the channel and gives the process a moment to end by itself.
    pub(super) async fn close(mut self) {
        self.stdin = None;
        // A process that stays is stopped when this is dropped.
        let _ = tokio::time::timeout(END, self.child.wait()).await;
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // The id is there only while nobody has waited for the end of the
        // process, so it can't belong to another process by now.
        #[cfg(unix)]
        if let Some(group) = self
            .child
            .id()
            .and_then(|id| i32::try_from(id).ok())
            .and_then(rustix::process::Pid::from_raw)
        {
            // It fails when the whole group is gone already.
            let _ = rustix::process::kill_process_group(
                group,
                rustix::process::Signal::KILL,
            );
        }
        // For systems without groups. It fails when the process is gone
        // already.
        let _ = self.child.start_kill();
    }
}
