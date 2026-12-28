//! The nodes that the colours alone don't settle.
//!
//! One fact can have very many blank nodes. So these methods go from fact to
//! fact and look at each one once, and not again for each of its nodes.

use {
    super::{super::ComparisonError, Colours, Steps},
    std::collections::{HashMap, HashSet},
};

/// The nodes in a fact that are not the only one of their colour.
#[derive(Clone, Copy)]
enum Open {
    None,
    One(usize),
    More,
}

impl Colours<'_> {
    /// Leaves out each node of which it is clear by now what it corresponds
    /// to: it is the only one of its colour, or it touches only such nodes.
    /// Nodes of the second kind can be exchanged when they have the same
    /// colour.
    pub(in crate::rdf) fn unsettled(
        &self,
        nodes: Vec<usize>,
        steps: &mut Steps,
    ) -> Result<Vec<usize>, ComparisonError> {
        let mut seen: HashMap<usize, Open> = HashMap::new();
        let mut unsettled = Vec::new();
        for node in nodes {
            if self.is_pair(node) {
                continue;
            }
            for &fact in &self.around[node] {
                steps.take(1)?;
                let open = if let Some(open) = seen.get(&fact) {
                    *open
                } else {
                    steps.take(self.facts[fact].places.len())?;
                    let open = self.open(fact);
                    seen.insert(fact, open);
                    open
                };
                let alone = match open {
                    Open::None => true,
                    Open::One(one) => one == node,
                    Open::More => false,
                };
                if !alone {
                    unsettled.push(node);
                    break;
                }
            }
        }
        Ok(unsettled)
    }

    fn open(&self, fact: usize) -> Open {
        let mut open = Open::None;
        for &node in &self.facts[fact].places {
            if self.is_pair(node) {
                continue;
            }
            match open {
                Open::None => open = Open::One(node),
                Open::One(one) if one == node => {},
                _ => return Open::More,
            }
        }
        open
    }

    fn is_pair(&self, node: usize) -> bool {
        self.counts[self.current[node]].is_pair()
    }

    /// Groups of nodes that touch each other.
    pub(in crate::rdf) fn groups(
        &self,
        nodes: &[usize],
        steps: &mut Steps,
    ) -> Result<Vec<Vec<usize>>, ComparisonError> {
        let mut open: HashSet<usize> = nodes.iter().copied().collect();
        let mut seen = HashSet::new();
        let mut groups = Vec::new();
        for &first in nodes {
            if !open.remove(&first) {
                continue;
            }
            let mut group = vec![first];
            let mut next = 0;
            while let Some(&node) = group.get(next) {
                next += 1;
                for &fact in &self.around[node] {
                    steps.take(1)?;
                    if !seen.insert(fact) {
                        continue;
                    }
                    steps.take(self.facts[fact].places.len())?;
                    for other in &self.facts[fact].places {
                        if open.remove(other) {
                            group.push(*other);
                        }
                    }
                }
            }
            groups.push(group);
        }
        Ok(groups)
    }
}
