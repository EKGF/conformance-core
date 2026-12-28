//! Known failures. The list belongs to the product, not to the suite.
//!
//! ```toml
//! [[failure]]
//! check = "chain-1/entails"
//! result = "nothing-found"
//! reason = "No rule for transitive properties yet."
//! link = "https://example.org/issues/1"
//! ```

mod file;
mod verdict;

#[cfg(test)]
mod tests;

pub use file::{KnownFailure, KnownFailures, KnownFailuresError};
pub(crate) use verdict::Verdict;
