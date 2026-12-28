//! The example product that knows nothing, with a list of known failures.

mod products;

use {
    conformance_core::{known::KnownFailures, runner::Runner},
    std::process::ExitCode,
};

#[tokio::main]
async fn main() -> ExitCode {
    let suite = products::example().await;
    let known = |name: &str| {
        KnownFailures::open(format!("tests/known-failures/{name}.toml"))
    };
    let [logic, membership, syntax] = products::selections(&suite);
    let logic = logic.known_failures(known("nothing-logic").await.unwrap());
    let syntax = syntax.known_failures(known("nothing-syntax").await.unwrap());
    let mut runner = Runner::new(products::Nothing);
    let names = ["validation", "derivation", "evaluation"];
    for (name, selection) in
        names.iter().zip(products::result_selections(&suite))
    {
        let known = known(&format!("nothing-{name}")).await.unwrap();
        runner = runner.select(selection.known_failures(known));
    }
    for (name, selection) in ["querying", "updating"]
        .iter()
        .zip(products::statement_selections(&suite))
    {
        let known = known(&format!("nothing-{name}")).await.unwrap();
        runner = runner.select(selection.known_failures(known));
    }
    runner
        .select(logic)
        .select(membership)
        .select(syntax)
        .main()
        .await
}
