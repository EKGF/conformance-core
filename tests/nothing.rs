//! The example product that knows nothing, with a list of known failures.

mod products;

use conformance_core::known::KnownFailures;
use conformance_core::runner::Runner;
use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    let suite = products::example().await;
    let known = |name| KnownFailures::open(format!("tests/known-failures/{name}.toml"));
    let [logic, membership, syntax] = products::selections(&suite);
    let logic = logic.known_failures(known("nothing-logic").await.unwrap());
    let syntax = syntax.known_failures(known("nothing-syntax").await.unwrap());
    Runner::new(products::Nothing)
        .select(logic)
        .select(membership)
        .select(syntax)
        .main()
        .await
}
