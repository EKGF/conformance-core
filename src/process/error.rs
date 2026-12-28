//! What can go wrong with a process.

use {
    crate::judge::{Answer, ProductErrorKind},
    std::{io, time::Duration},
};

/// What went wrong with the process of a product.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ProcessError {
    /// The process can't be started.
    #[error("the process can't be started: {0}")]
    Start(io::Error),
    /// The process did not introduce itself in time.
    #[error("the process said nothing in the first {} s{stderr}", limit.as_secs_f64())]
    SilentStart {
        /// The time that it had.
        limit:  Duration,
        /// The end of what it wrote to stderr.
        stderr: String,
    },
    /// The process ended.
    #[error("the process ended ({status}){stderr}")]
    Ended {
        /// How it ended.
        status: String,
        /// The end of what it wrote to stderr.
        stderr: String,
    },
    /// The process speaks another version of the protocol.
    #[error(
        "the process speaks protocol {found}, but this version speaks \
         {supported}"
    )]
    OtherProtocol {
        /// The version of the process.
        found:     u32,
        /// The version of this crate.
        supported: u32,
    },
    /// A line is not what the protocol asks for.
    #[error(
        "{what}. The process wrote: {line:?}. Output of the product itself \
         must go to stderr"
    )]
    Line {
        /// What is wrong.
        what: String,
        /// The start of the line.
        line: String,
    },
    /// A line is too long.
    #[error("the process wrote a line of more than {limit} bytes")]
    LineTooLong {
        /// The longest line that is read.
        limit: usize,
    },
    /// The file with facts is not there or is wrong.
    #[error("the file with facts can't be used: {0}")]
    Facts(String),
    /// The file with facts is too large.
    #[error("the file with facts has more than {limit} bytes")]
    TooManyFacts {
        /// The largest file that is read.
        limit: u64,
    },
    /// The channel or the temporary folder of the runner failed.
    #[error("the runner can't reach the process: {0}")]
    Io(#[from] io::Error),
    /// The process is not started any more after several failures.
    #[error("the process is not started again: {0}")]
    GivenUp(String),
}

impl ProcessError {
    /// The answer of a product that has this problem.
    pub(super) fn into_answer(self) -> Answer {
        let text = self.to_string();
        match self {
            Self::Start(_) |
            Self::SilentStart { .. } |
            Self::Ended { .. } |
            Self::GivenUp(_) => Answer::Crash(text),
            Self::TooManyFacts { .. } => {
                Answer::error(ProductErrorKind::Limit, text)
            },
            Self::OtherProtocol { .. } |
            Self::Line { .. } |
            Self::LineTooLong { .. } |
            Self::Facts(_) => Answer::error(ProductErrorKind::Protocol, text),
            Self::Io(_) => Answer::error(ProductErrorKind::Internal, text),
        }
    }
}
