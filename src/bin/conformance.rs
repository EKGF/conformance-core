//! The command `conformance`.

use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode { conformance_core::command::main().await }
