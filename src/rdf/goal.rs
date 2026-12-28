//! Does a goal follow from facts?
//!
//! A blank node in the goal means "there is something". So the goal follows
//! when every blank node can stand for one term, the same everywhere, such
//! that all facts of the goal are there. Two blank nodes may stand for the
//! same term. The facts pass by once; only possible matches are kept.

use {
    super::{
        ComparisonError,
        ComparisonLimit,
        Fact,
        Term,
        join::{Join, Pattern},
        limit::Steps,
    },
    std::collections::{HashMap, HashSet},
};

/// Looks for a goal in facts that arrive one at a time.
#[derive(Debug)]
pub struct GoalSearch {
    limit:        ComparisonLimit,
    /// Facts of the goal without a blank node that were not seen yet.
    open:         HashSet<Fact>,
    /// Facts of the goal with a blank node.
    patterns:     Vec<Pattern>,
    /// The patterns with this predicate. Under none: those with a blank node
    /// in it.
    by_predicate: HashMap<Option<Term>, Vec<usize>>,
    /// Numbers for the terms that blank nodes may stand for.
    terms:        HashMap<Term, u32>,
    kept:         usize,
}

/// Whether a goal follows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GoalResult {
    /// All of the goal is in the facts.
    Found,
    /// These facts of the goal are not there, or not with one meaning for each
    /// blank node.
    Missing(Vec<Fact>),
}

impl GoalSearch {
    /// A search for these facts. Blank nodes are private to the goal, whatever
    /// their labels.
    #[must_use]
    pub fn new(
        goal: impl IntoIterator<Item = Fact>,
        limit: ComparisonLimit,
    ) -> Self {
        let (blank, open): (HashSet<_>, HashSet<_>) =
            goal.into_iter().partition(Fact::has_blank);
        let mut blank: Vec<_> = blank.into_iter().collect();
        blank.sort_unstable();
        let mut numbers = HashMap::new();
        let mut by_predicate: HashMap<_, Vec<_>> = HashMap::new();
        let patterns: Vec<_> = blank
            .into_iter()
            .map(|fact| Pattern::new(fact, &mut numbers))
            .collect();
        for (at, pattern) in patterns.iter().enumerate() {
            by_predicate
                .entry(pattern.predicate().cloned())
                .or_default()
                .push(at);
        }
        Self {
            limit,
            open,
            patterns,
            by_predicate,
            terms: HashMap::new(),
            kept: 0,
        }
    }

    /// Looks at one fact.
    ///
    /// # Errors
    /// When too many possible matches would have to be kept.
    pub fn see(&mut self, fact: &Fact) -> Result<(), ComparisonError> {
        self.open.remove(fact);
        if self.patterns.is_empty() {
            return Ok(());
        }
        let key = Some(fact.predicate.clone());
        let fixed = self.by_predicate.get(&key).into_iter().flatten();
        let open = self.by_predicate.get(&None).into_iter().flatten();
        for &at in fixed.chain(open) {
            if self.patterns[at].see(fact, &mut self.terms) {
                self.kept += 1;
                if self.kept > self.limit.facts {
                    return Err(ComparisonError::Facts {
                        limit: self.limit.facts,
                    });
                }
            }
        }
        Ok(())
    }

    /// The result, after the last fact.
    ///
    /// # Errors
    /// When the search takes too many steps, and nothing else is missing.
    pub fn finish(self) -> Result<GoalResult, ComparisonError> {
        let mut missing: Vec<_> = self.open.into_iter().collect();
        let mut steps = Steps::new(self.limit);
        let mut unknown = None;
        for group in Pattern::groups(self.patterns) {
            let found = if group.iter().any(Pattern::has_no_match) {
                Ok(false)
            } else {
                Join::new(&group).has_match(&mut steps)
            };
            match found {
                Ok(true) => {},
                Ok(false) => {
                    missing.extend(group.into_iter().map(Pattern::into_fact));
                },
                Err(error) => unknown = Some(error),
            }
        }
        // What is missing is missing, also when the search for another part
        // takes too long.
        if missing.is_empty() &&
            let Some(error) = unknown
        {
            return Err(error);
        }
        missing.sort_unstable();
        Ok(if missing.is_empty() {
            GoalResult::Found
        } else {
            GoalResult::Missing(missing)
        })
    }
}
