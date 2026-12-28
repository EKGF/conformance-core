//! Sets of facts, and whether two are the same.

use {
    super::{
        ComparisonError,
        ComparisonLimit,
        Fact,
        limit::Steps,
        renaming::{Renaming, Unmatched},
        shapes::odd_shapes,
    },
    std::collections::HashSet,
};

/// A set of facts in memory, up to a limit.
#[derive(Debug, Clone)]
pub struct FactSet {
    facts: HashSet<Fact>,
    limit: ComparisonLimit,
}

/// How two sets of facts differ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Comparison {
    /// They are the same, apart from the labels of blank nodes.
    Same,
    /// They differ. For facts with blank nodes the lists can be longer than
    /// the smallest difference.
    Different {
        /// Expected, but not there.
        missing: Vec<Fact>,
        /// There, but not expected.
        extra:   Vec<Fact>,
    },
}

impl FactSet {
    /// An empty set.
    #[must_use]
    pub fn new(limit: ComparisonLimit) -> Self {
        Self { facts: HashSet::new(), limit }
    }

    /// Adds a fact.
    ///
    /// # Errors
    /// When the set is full.
    pub fn insert(&mut self, fact: Fact) -> Result<(), ComparisonError> {
        self.facts.insert(fact);
        if self.facts.len() > self.limit.facts {
            return Err(ComparisonError::Facts { limit: self.limit.facts });
        }
        Ok(())
    }

    /// The number of facts.
    #[must_use]
    pub fn len(&self) -> usize { self.facts.len() }

    /// Whether there is no fact.
    #[must_use]
    pub fn is_empty(&self) -> bool { self.facts.is_empty() }

    /// The facts, in no particular order.
    pub fn iter(&self) -> impl Iterator<Item = &Fact> { self.facts.iter() }

    /// Compares this set, which is expected, with the set that a product gave.
    /// Labels of blank nodes don't count, but each must be renamed to exactly
    /// one other.
    ///
    /// # Errors
    /// When matching the blank nodes takes too many steps, and nothing else
    /// shows a difference.
    pub fn compare(&self, given: &Self) -> Result<Comparison, ComparisonError> {
        let (expected_blank, mut missing) = self.split(given);
        let (given_blank, mut extra) = given.split(self);
        let mut steps = Steps::new(self.limit);
        let found =
            Renaming::difference(&expected_blank, &given_blank, &mut steps);
        let unmatched: Option<Unmatched> = match found {
            Ok(unmatched) => unmatched,
            Err(error) => {
                // Some differences are certain without a search.
                let odd = odd_shapes(&expected_blank, &given_blank);
                if missing.is_empty() &&
                    extra.is_empty() &&
                    odd.iter().all(Vec::is_empty)
                {
                    return Err(error);
                }
                Some(odd)
            },
        };
        if let Some([only_expected, only_given]) = unmatched {
            let pick = |facts: &[&Fact], numbers: Vec<usize>| {
                numbers
                    .into_iter()
                    .map(|n| facts[n].clone())
                    .collect::<Vec<_>>()
            };
            missing.extend(pick(&expected_blank, only_expected));
            extra.extend(pick(&given_blank, only_given));
        }
        if missing.is_empty() && extra.is_empty() {
            return Ok(Comparison::Same);
        }
        missing.sort_unstable();
        extra.sort_unstable();
        Ok(Comparison::Different { missing, extra })
    }

    /// The facts with a blank node, and those without one that `other` doesn't
    /// have.
    fn split(&self, other: &Self) -> (Vec<&Fact>, Vec<Fact>) {
        let (blank, ground): (Vec<_>, Vec<_>) =
            self.facts.iter().partition(|fact| fact.has_blank());
        let only = ground
            .into_iter()
            .filter(|fact| !other.facts.contains(*fact))
            .cloned()
            .collect();
        (blank, only)
    }
}

impl IntoIterator for FactSet {
    type IntoIter = std::collections::hash_set::IntoIter<Fact>;
    type Item = Fact;

    fn into_iter(self) -> Self::IntoIter { self.facts.into_iter() }
}
