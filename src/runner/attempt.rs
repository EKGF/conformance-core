//! Asks a product one question, with a time limit, and survives what goes
//! wrong.
//!
//! Each question runs on a thread of its own. A product that never gives
//! control back can't be stopped from inside its process; its thread is left
//! behind then, and the run goes on. The end of the process ends the thread.

use {
    super::{
        selection::{Selected, Selection},
        settings::Settings,
    },
    crate::{
        index::DocumentName,
        judge::Answer,
        product::{Judged, Prepared, Product, Reply, Sent, prepare},
    },
    std::{
        any::Any,
        sync::{
            Arc,
            Mutex,
            PoisonError,
            mpsc::{Receiver, RecvTimeoutError, Sender, channel},
        },
        thread::{Builder, JoinHandle},
        time::Duration,
    },
    tokio::runtime::Handle,
};

/// The stack of the thread of a question. Products can use much of it.
const STACK: usize = 16 * 1024 * 1024;
/// How long a product may take to stop after its time is over.
const GRACE: Duration = Duration::from_secs(1);

pub(super) struct Asker<P> {
    pub(super) product: Arc<P>,
    runtime:            Handle,
    settings:           Settings,
    /// Held during a question when the product takes only one at a time.
    turn:               Mutex<()>,
}

/// What came out of a question.
pub(super) struct Attempt {
    /// The answer, or what is wrong with the suite.
    pub(super) judged:   Result<Judged, String>,
    /// The versions that were used instead of the documents that count.
    pub(super) versions: Vec<DocumentName>,
}

/// What the thread of a question tells.
enum Step {
    /// The product has the question now.
    Asked(Vec<DocumentName>),
    Answered(Answer),
    /// The product sent its result, and the runner looks at it now.
    Judging,
    Judged(Judged),
    /// Something is wrong with the suite.
    Damaged(String),
}

impl<P: Product> Asker<P> {
    /// Call it inside the runtime.
    pub(super) fn new(product: Arc<P>, settings: Settings) -> Self {
        Self {
            product,
            runtime: Handle::current(),
            settings,
            turn: Mutex::new(()),
        }
    }

    pub(super) fn ask(
        &self,
        selection: &Arc<Selection>,
        at: Selected,
    ) -> Attempt {
        let turn = self.product.one_at_a_time().then(|| {
            // A panic of another check has nothing to do with this one.
            self.turn.lock().unwrap_or_else(PoisonError::into_inner)
        });
        let (steps, received) = channel();
        let (product, selection) =
            (Arc::clone(&self.product), Arc::clone(selection));
        let settings = self.settings;
        let runtime = self.runtime.clone();
        let thread = Builder::new()
            .name("question".to_owned())
            .stack_size(STACK)
            .spawn(move || {
                // The future starts here, because it may be tied to its thread.
                runtime.block_on(Self::work(
                    product, selection, at, settings, steps,
                ));
            });
        let attempt = match thread {
            Ok(thread) => self.follow(thread, &received),
            Err(error) => {
                Attempt {
                    judged:   Err(format!(
                        "no thread for the question: {error}"
                    )),
                    versions: Vec::new(),
                }
            },
        };
        drop(turn);
        attempt
    }

    async fn work(
        product: Arc<P>,
        selection: Arc<Selection>,
        at: Selected,
        settings: Settings,
        steps: Sender<Step>,
    ) {
        // Nobody listens any more when the time was over. That is no error
        // here.
        let tell = |step| drop(steps.send(step));
        if let Err(answer) = product.prepare().await {
            return tell(Step::Answered(answer));
        }
        let (case, check) = selection.get(at);
        let prepared = prepare(
            &selection.suite,
            case,
            check,
            (&selection.profile, selection.semantics.as_ref()),
            |media_type| product.reads(media_type),
            settings.comparison,
        );
        let (question, mut sink) = match prepared.await {
            Ok(Prepared::Ask(question, sink)) => (question, sink),
            Ok(Prepared::Unreadable(why)) => {
                return tell(Step::Answered(Answer::Unsupported(why)))
            },
            Err(error) => return tell(Step::Damaged(error.to_string())),
        };
        tell(Step::Asked(question.versions(check)));
        let reply = tokio::time::timeout(
            settings.time,
            product.answer(&question, &mut sink),
        );
        let sent = match reply.await {
            Ok(Reply::Answer(answer)) => {
                return tell(Step::Answered(answer.of_product()));
            },
            Err(_) => {
                let answer = Answer::TimeLimit(settings.time);
                return tell(Step::Answered(answer));
            },
            Ok(Reply::Facts { contradiction }) => Sent::Facts { contradiction },
            Ok(Reply::Report) => Sent::Report,
            Ok(Reply::Nodes) => Sent::Nodes,
            Ok(Reply::Solutions) => Sent::Solutions,
            Ok(Reply::Boolean(answer)) => Sent::Boolean(answer),
            Ok(Reply::Written) => Sent::Written,
        };
        tell(Step::Judging);
        tell(Step::Judged(sink.judge(sent)));
    }

    fn follow(
        &self,
        thread: JoinHandle<()>,
        steps: &Receiver<Step>,
    ) -> Attempt {
        let mut versions = Vec::new();
        let mut limit = self.settings.start;
        let mut wait = limit;
        let mut judging = false;
        let judged = loop {
            let answer = match steps.recv_timeout(wait) {
                Ok(Step::Asked(used)) => {
                    versions = used;
                    limit = self.settings.time;
                    wait = limit.saturating_add(GRACE);
                    continue;
                },
                Ok(Step::Damaged(why)) => break Err(why),
                // This is no time of the product, so it starts again. When it
                // is over, the thread is left behind.
                Ok(Step::Judging) => {
                    judging = true;
                    continue;
                },
                Ok(Step::Judged(judged)) => break Ok(judged),
                Ok(Step::Answered(answer)) => answer,
                Err(RecvTimeoutError::Timeout) if judging => {
                    Answer::NotDecided(format!(
                        "judging it takes more than {} s",
                        limit.as_secs_f64()
                    ))
                },
                Err(RecvTimeoutError::Timeout) => Answer::TimeLimit(limit),
                Err(RecvTimeoutError::Disconnected) => {
                    let what = match thread.join() {
                        Ok(()) => {
                            "the question ended without an answer".to_owned()
                        },
                        Err(panic) => {
                            format!("panic: {}", panic_message(&*panic))
                        },
                    };
                    if judging {
                        break Err(format!("the judge broke down: {what}"));
                    }
                    Answer::Crash(what)
                },
            };
            break Ok(answer.into());
        };
        Attempt { judged, versions }
    }
}

fn panic_message(panic: &(dyn Any + Send)) -> &str {
    panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("no message")
}
