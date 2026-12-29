//! Compares the result of a product with the expected one: a validation
//! report, new facts or a list of nodes. `docs/reports.md` has the rules.

mod describe;
mod error;
mod nodes;
mod parts;
mod path;
mod report;
mod result;
mod values;

#[cfg(test)]
mod tests;

pub(crate) use {
    describe::Described,
    error::ResultError,
    nodes::node_fact,
    result::{ResultComparison, ResultKind, Verdict},
};
