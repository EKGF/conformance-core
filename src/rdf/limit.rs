//! Limits of the comparison. Matching blank nodes can take very long for
//! some inputs, so it stops with an error instead.

/// How much work and memory a comparison may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComparisonLimit {
    /// The most steps. A step looks at one fact or one possible match.
    pub steps: u64,
    /// The most facts that are kept in memory.
    pub facts: usize,
}

impl Default for ComparisonLimit {
    /// 20 million steps, which take seconds in an optimized build, and one
    /// million facts.
    fn default() -> Self { Self { steps: 20_000_000, facts: 1_000_000 } }
}

/// A comparison met its limit. Nothing is known about the answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ComparisonError {
    /// Too many steps.
    #[error("no result after {limit} steps of matching blank nodes")]
    Steps {
        /// The most steps.
        limit: u64,
    },
    /// Too many facts.
    #[error("more than {limit} facts would have to be kept")]
    Facts {
        /// The most facts.
        limit: usize,
    },
    /// Too long a text.
    #[error("a result with more than {limit} bytes is not read")]
    Text {
        /// The most bytes.
        limit: u64,
    },
}

/// Counts steps up to a limit.
pub(super) struct Steps {
    left:  u64,
    limit: u64,
}

impl Steps {
    pub(super) const fn new(limit: ComparisonLimit) -> Self {
        Self { left: limit.steps, limit: limit.steps }
    }

    pub(super) fn take(&mut self, count: usize) -> Result<(), ComparisonError> {
        match self.left.checked_sub(count as u64) {
            Some(left) => {
                self.left = left;
                Ok(())
            },
            None => Err(self.exhausted()),
        }
    }

    pub(super) const fn exhausted(&self) -> ComparisonError {
        ComparisonError::Steps { limit: self.limit }
    }
}
