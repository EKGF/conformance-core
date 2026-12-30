//! Runs the checks of a suite against a product, each as a test of its own.

mod attempt;
mod error;
mod expected;
mod judgement;
mod outcome;
mod record;
mod run;
mod selection;
mod settings;
#[cfg(feature = "command")]
mod single;
mod summary;

#[cfg(feature = "command")]
pub(crate) use judgement::Judgement;
#[cfg(feature = "command")]
pub(crate) use single::SingleChecks;
pub use {
    error::RunnerError,
    expected::UnexpectedNumber,
    outcome::{RunOutcome, SelectionResult},
    record::{CheckResult, Record},
    run::Runner,
    selection::Selection,
};
