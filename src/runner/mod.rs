//! Runs the checks of a suite against a product, each as a test of its own.

mod attempt;
mod error;
mod outcome;
mod record;
mod run;
mod selection;
mod settings;
mod summary;

pub use error::RunnerError;
pub use outcome::{RunOutcome, SelectionResult};
pub use record::{CheckResult, Record};
pub use run::Runner;
pub use selection::Selection;
