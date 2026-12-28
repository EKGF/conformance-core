//! The example product with a table of answers. It passes every check of the
//! example suite.

mod products;

use {conformance_core::runner::Runner, std::process::ExitCode};

#[tokio::main]
async fn main() -> ExitCode {
    let suite = products::example().await;
    let runner = products::selections(&suite)
        .into_iter()
        .chain(products::result_selections(&suite))
        .fold(Runner::new(products::Table), Runner::select);
    runner.main().await
}
