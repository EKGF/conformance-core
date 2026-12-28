//! Runs the checks on queries and updates.

use {
    super::arguments,
    conformance_core::{
        product::Product,
        runner::{RunOutcome, Runner, Selection},
        suite::Suite,
    },
};

/// The selections with a query or an update.
pub fn statement_selections(suite: &Suite) -> [Selection; 2] {
    ["sparql11-query", "sparql11-update"]
        .map(|profile| Selection::new(suite, profile.parse().unwrap()))
}

/// Asks a product all of them.
pub async fn run_all(product: impl Product, suite: &Suite) -> RunOutcome {
    let runner = statement_selections(suite)
        .into_iter()
        .fold(Runner::new(product), Runner::select);
    runner.run(&arguments(&[])).await.unwrap()
}
