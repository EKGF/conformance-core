//! Runs the checks of a suite against a product, each as a test of its own.

mod attempt;
mod error;
mod expected;
mod expected_file;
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
mod told;

#[cfg(feature = "command")]
pub(crate) use judgement::Judgement;
#[cfg(feature = "command")]
pub(crate) use single::SingleChecks;
#[cfg(feature = "command")]
pub(crate) use told::{Compared, Told};
pub use {
    error::RunnerError,
    expected::UnexpectedNumber,
    expected_file::{ExpectedResults, ExpectedResultsError},
    outcome::{RunOutcome, SelectionResult},
    record::{CheckResult, Record},
    run::Runner,
    selection::Selection,
};
