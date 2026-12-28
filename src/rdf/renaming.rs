//! Finds a one-to-one renaming of blank nodes between two lists of facts.
//!
//! The [`Colours`] settle most nodes. The nodes that are left fall apart into
//! groups that touch each other only through settled nodes. Each group is
//! matched on its own: a group that fits one of two equal groups fits the other
//! too, so a choice for one group is never taken back because of another.
//! Inside a group one node is tried after the other.
//!
//! Colours come from hashes, so two different nodes can have the same one by
//! accident. The renaming is compared fact by fact at the end, so that can
//! never make two different lists the same.

use {
    super::{
        BlankLabel,
        ComparisonError,
        Fact,
        Term,
        colours::Colours,
        limit::Steps,
    },
    std::collections::{HashMap, HashSet},
};

/// Choices inside choices. Real input needs a few; the limit is there because
/// each level takes a part of the stack.
const MAX_DEPTH: usize = 250;

/// The facts of the left and the right list that don't fit, by their numbers.
pub(super) type Unmatched = [Vec<usize>; 2];

pub(super) struct Renaming<'f, 's> {
    left:    &'f [&'f Fact],
    right:   &'f [&'f Fact],
    colours: Colours<'f>,
    steps:   &'s mut Steps,
}

impl<'f, 's> Renaming<'f, 's> {
    /// None if a renaming exists. Otherwise the facts of each side that don't
    /// fit, or all when the colours alone show no difference.
    pub(super) fn difference(
        left: &'f [&'f Fact],
        right: &'f [&'f Fact],
        steps: &'s mut Steps,
    ) -> Result<Option<Unmatched>, ComparisonError> {
        let colours =
            Colours::new(left.iter().copied(), right.iter().copied(), steps)?;
        let odd = colours.odd_facts();
        let mut all = Self { left, right, colours, steps };
        if left.len() == right.len() && all.colours.is_even() {
            let nodes = (0..all.colours.nodes()).collect();
            if all.solve(nodes, 0)? && all.is_right()? {
                return Ok(None);
            }
        }
        Ok(Some(
            if odd.iter().all(Vec::is_empty) {
                [(0..left.len()).collect(), (0..right.len()).collect()]
            } else {
                odd
            },
        ))
    }

    /// Settles these nodes, or says that it can't be done. Every colour has the
    /// same number of nodes on both sides.
    fn solve(
        &mut self,
        mut nodes: Vec<usize>,
        depth: usize,
    ) -> Result<bool, ComparisonError> {
        nodes.retain(|&node| !self.colours.is_settled(node));
        if nodes.is_empty() {
            return Ok(true);
        }
        if depth >= MAX_DEPTH {
            return Err(self.steps.exhausted());
        }
        let mut partners: HashMap<Vec<usize>, Vec<Vec<usize>>> = HashMap::new();
        let mut groups = Vec::new();
        for group in self.groups(&nodes)? {
            if self.colours.is_left(group[0]) {
                groups.push(group);
            } else {
                partners
                    .entry(self.colours_of(&group))
                    .or_default()
                    .push(group);
            }
        }
        for group in groups {
            let Some(partners) = partners.get_mut(&self.colours_of(&group))
            else {
                return Ok(false);
            };
            let mut found = None;
            for (number, partner) in partners.iter().enumerate().rev() {
                if self.fits(&group, partner, depth)? {
                    found = Some(number);
                    break;
                }
            }
            let Some(number) = found else {
                return Ok(false);
            };
            partners.swap_remove(number);
        }
        Ok(true)
    }

    fn colours_of(&self, group: &[usize]) -> Vec<usize> {
        let mut colours: Vec<_> = group
            .iter()
            .map(|&node| self.colours.colour(node))
            .collect();
        colours.sort_unstable();
        colours
    }

    /// Groups of nodes that touch each other.
    fn groups(
        &mut self,
        nodes: &[usize],
    ) -> Result<Vec<Vec<usize>>, ComparisonError> {
        let mut open: HashSet<usize> = nodes.iter().copied().collect();
        let mut groups = Vec::new();
        for &first in nodes {
            if !open.remove(&first) {
                continue;
            }
            let mut group = vec![first];
            let mut next = 0;
            while let Some(&node) = group.get(next) {
                next += 1;
                for other in self.colours.neighbours(node) {
                    self.steps.take(1)?;
                    if open.remove(&other) {
                        group.push(other);
                    }
                }
            }
            groups.push(group);
        }
        Ok(groups)
    }

    /// Whether a group of the left side corresponds to one of the right side.
    /// If not, nothing has changed.
    fn fits(
        &mut self,
        left: &[usize],
        right: &[usize],
        depth: usize,
    ) -> Result<bool, ComparisonError> {
        let mut sizes: HashMap<usize, usize> = HashMap::new();
        for &node in left {
            *sizes.entry(self.colours.colour(node)).or_default() += 1;
        }
        // A node of the rarest colour has the fewest partners.
        let Some(&node) = left
            .iter()
            .min_by_key(|&&node| (sizes[&self.colours.colour(node)], node))
        else {
            return Ok(true);
        };
        let colour = self.colours.colour(node);
        for &partner in right {
            if self.colours.colour(partner) != colour {
                continue;
            }
            let mark = self.colours.mark();
            if self.colours.pair(node, partner, self.steps)? &&
                self.solve([left, right].concat(), depth + 1)?
            {
                return Ok(true);
            }
            self.colours.go_back(mark);
        }
        Ok(false)
    }

    /// Whether the left facts, renamed, are the right facts. Both have the same
    /// number, and each fact is there once.
    fn is_right(&mut self) -> Result<bool, ComparisonError> {
        self.steps.take(self.left.len())?;
        let [left, right] = self.colours.sides().map(|side| {
            let mut side: Vec<_> = side.collect();
            side.sort_unstable_by_key(|&(_, colour)| colour);
            side
        });
        let names: HashMap<&BlankLabel, &BlankLabel> = left
            .into_iter()
            .zip(right)
            .map(|((left, _), (right, _))| (left, right))
            .collect();
        let right: HashSet<&Fact> = self.right.iter().copied().collect();
        Ok(self.left.iter().all(|fact| {
            let renamed = fact.map(|term| Self::rename(term, &names));
            right.contains(&renamed)
        }))
    }

    fn rename(term: &Term, names: &HashMap<&BlankLabel, &BlankLabel>) -> Term {
        match term {
            Term::Blank(label) => {
                Term::Blank((*names.get(label).unwrap_or(&label)).clone())
            },
            Term::Triple(triple) => {
                triple.map(|term| Self::rename(term, names)).into()
            },
            Term::Iri(_) | Term::Literal(_) => term.clone(),
        }
    }
}
