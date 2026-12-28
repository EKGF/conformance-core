//! Limits of a run.

use {crate::rdf::ComparisonLimit, std::time::Duration};

/// Limits of a run.
#[derive(Debug, Clone, Copy)]
pub(super) struct Settings {
    /// The time that the product has for one check.
    pub(super) time:       Duration,
    /// The time that the product has to get ready.
    pub(super) start:      Duration,
    /// The work of comparing facts.
    pub(super) comparison: ComparisonLimit,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            time:       Duration::from_secs(30),
            start:      Duration::from_secs(60),
            comparison: ComparisonLimit::default(),
        }
    }
}
