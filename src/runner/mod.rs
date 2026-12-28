//! Runs the checks of a suite against a product, each as a test of its own.

mod attempt;
mod error;
mod outcome;
mod record;
mod run;
mod selection;
mod settings;
mod summary;

pub use {
    error::RunnerError,
    outcome::{RunOutcome, SelectionResult},
    record::{CheckResult, Record},
    run::Runner,
    selection::Selection,
};
