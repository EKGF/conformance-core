//! The start of the command.

use {
    super::arguments::{Action, Arguments},
    clap::Parser,
    std::process::ExitCode,
};

/// The exit code when the command could not do its work. A check that fails
/// gives 101.
const TROUBLE: u8 = 2;

/// Runs the command with the arguments of this process.
///
/// The runtime needs its timer and its input and output, as `#[tokio::main]`
/// gives them.
pub async fn main() -> ExitCode {
    let result = match Arguments::parse().action {
        Action::Run(arguments) => arguments.run().await,
        Action::List(arguments) => arguments.list().await,
        Action::Ask(arguments) => arguments.ask().await,
        Action::Compare(arguments) => arguments.compare().await,
    };
    result.unwrap_or_else(|error| {
        eprintln!("error: {error}");
        ExitCode::from(TROUBLE)
    })
}
