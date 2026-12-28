//! A process as a product.

use {
    super::{ProcessError, files::Files, message::Hello, session::Session},
    crate::{
        index::MediaType,
        judge::Answer,
        product::{
            FactSink,
            Product,
            ProductIdentity,
            Question,
            Reply,
            SinkError,
        },
    },
    std::{process::Command, sync::OnceLock, time::Duration},
    tokio::sync::Mutex,
};

/// After so many starts in a row that fail, the process is not started again.
const MAX_FAILED_STARTS: u32 = 3;

/// A product that runs as a process of its own.
///
/// The process starts at the first question and stays. After a crash, a
/// time limit or a wrong line it is stopped, and the next question gets a
/// new one.
#[derive(Debug)]
pub struct ProcessProduct {
    state:       Mutex<State>,
    /// What the process said about itself at its first start.
    hello:       OnceLock<Hello>,
    start_limit: Duration,
    max_facts:   u64,
}

#[derive(Debug)]
struct State {
    command:       tokio::process::Command,
    /// Taken out during a question. So a question that is given up takes
    /// its process with it.
    session:       Option<Session>,
    files:         Option<Files>,
    next_id:       u64,
    failed_starts: u32,
}

impl ProcessProduct {
    /// A product that is started with this command. Its stdin, stdout and
    /// stderr are set by the runner.
    #[must_use]
    pub fn new(command: Command) -> Self {
        Self {
            state:       Mutex::new(State {
                command:       command.into(),
                session:       None,
                files:         None,
                next_id:       1,
                failed_starts: 0,
            }),
            hello:       OnceLock::new(),
            start_limit: Duration::from_secs(30),
            max_facts:   256 * 1024 * 1024,
        }
    }

    /// The time that the process has for its first line. 30 seconds by default.
    /// It must be shorter than the start limit of the runner.
    #[must_use]
    pub const fn start_limit(mut self, limit: Duration) -> Self {
        self.start_limit = limit;
        self
    }

    /// The largest file with facts, in bytes. 256 MiB by default.
    #[must_use]
    pub const fn max_facts(mut self, bytes: u64) -> Self {
        self.max_facts = bytes;
        self
    }

    /// Makes sure that there is a process that waits for a question.
    async fn get_ready(&self) -> Result<(), ProcessError> {
        let mut state = self.state.lock().await;
        if let Some(session) = &mut state.session {
            if session.is_ready().await {
                return Ok(());
            }
            // It ended, or wrote a line that nobody asked for. A new process
            // keeps that away from the next question.
            state.session = None;
        }
        if state.failed_starts >= MAX_FAILED_STARTS {
            return Err(ProcessError::GivenUp(format!(
                "{MAX_FAILED_STARTS} starts failed"
            )));
        }
        let result =
            match Session::start(&mut state.command, self.start_limit).await {
                Ok((session, hello))
                    if *self.hello.get_or_init(|| hello.clone()) == hello =>
                {
                    state.session = Some(session);
                    Ok(())
                },
                Ok((_, hello)) => {
                    Err(ProcessError::Line {
                        what: "the process says something else about itself \
                               than at its first start"
                            .to_owned(),
                        line: format!("{hello:?}"),
                    })
                },
                Err(error) => Err(error),
            };
        state.failed_starts = if result.is_ok() {
            0
        } else {
            state.failed_starts + 1
        };
        result
    }

    /// Why the process should not get this question at all.
    fn not_supported(&self, question: &Question) -> Option<Answer> {
        let hello = self.hello.get()?;
        let task = question.task();
        if !hello.tasks.contains(&task) {
            return Some(Answer::Unsupported(format!(
                "{} has no {task}",
                hello.product
            )));
        }
        let semantics = question.semantics.as_ref()?;
        (!hello.semantics.is_empty() && !hello.semantics.contains(semantics))
            .then(|| {
                Answer::Unsupported(format!(
                    "{} has no {semantics}",
                    hello.product
                ))
            })
    }

    async fn ask(
        &self,
        question: &Question,
        facts: &mut FactSink,
    ) -> Result<Reply, ProcessError> {
        let mut state = self.state.lock().await;
        let id = state.next_id;
        state.next_id += 1;
        if state.files.is_none() {
            state.files = Some(Files::new()?);
        }
        let (Some(files), Some(mut session)) =
            (state.files.take(), state.session.take())
        else {
            return Err(ProcessError::GivenUp(
                "there is no process".to_owned(),
            ));
        };
        let files = state.files.insert(files);
        let request = files.request(id, question).await?;
        // An error or a given up question drops the session here, which stops
        // the process.
        let reply = session.ask(&request, self.max_facts).await?;
        if !matches!(reply, Reply::Answer(_) | Reply::Boolean(_)) {
            let written = reply == Reply::Written;
            self.read_result(&request.facts, facts, written).await?;
        }
        Files::remove(&request.facts).await?;
        state.session = Some(session);
        Ok(reply)
    }

    /// Reads facts, or a file in the format that was asked for.
    async fn read_result(
        &self,
        path: &std::path::Path,
        facts: &mut FactSink,
        written: bool,
    ) -> Result<(), ProcessError> {
        let unusable =
            |error: std::io::Error| ProcessError::Facts(error.to_string());
        let file = tokio::fs::File::open(path).await.map_err(unusable)?;
        if file.metadata().await.map_err(unusable)?.len() > self.max_facts {
            return Err(ProcessError::TooManyFacts { limit: self.max_facts });
        }
        let result = if written {
            facts.send_written(file).await
        } else {
            facts.send_all(file).await
        };
        match result {
            Err(SinkError::Source(error)) => Err(unusable(error)),
            Err(SinkError::Read(error)) => {
                Err(ProcessError::Facts(error.to_string()))
            },
            // The process sends a file, so its columns are never sent apart.
            Err(SinkError::Before(why) | SinkError::Columns(why)) => {
                Err(ProcessError::Facts(why))
            },
            // The sink remembers that it was full, and the runner says so.
            Err(SinkError::Limit(_)) | Ok(()) => Ok(()),
        }
    }
}

impl Product for ProcessProduct {
    fn identity(&self) -> Option<ProductIdentity> {
        self.hello.get().map(|hello| {
            ProductIdentity {
                name:    hello.product.clone(),
                version: hello.version.clone(),
                iri:     hello.iri.clone(),
            }
        })
    }

    fn reads(&self, media_type: &MediaType) -> bool {
        self.hello
            .get()
            .is_some_and(|hello| hello.media_types.contains(media_type))
    }

    async fn answer(&self, question: &Question, facts: &mut FactSink) -> Reply {
        if let Some(answer) = self.not_supported(question) {
            return answer.into();
        }
        self.ask(question, facts)
            .await
            .unwrap_or_else(|error| error.into_answer().into())
    }

    async fn prepare(&self) -> Result<(), Answer> {
        self.get_ready().await.map_err(ProcessError::into_answer)
    }

    fn one_at_a_time(&self) -> bool { true }

    async fn finish(&self) {
        let mut state = self.state.lock().await;
        if let Some(session) = state.session.take() {
            session.close().await;
        }
        // Removes the temporary folder.
        state.files = None;
    }
}
