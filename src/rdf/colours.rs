//! Colours for the blank nodes of two sets of facts.
//!
//! Every blank node gets a colour that depends on the facts around it, then on
//! the colours around it, and so on, until no colour splits any more. Both sets
//! are coloured together, so nodes that correspond always have the same colour.
//!
//! After the first round only the facts around a node with a new colour are
//! looked at again. So long lists and large reports take a time that grows
//! with their size, and not with its square.

use {
    super::{BlankLabel, ComparisonError, Fact, Term, limit::Steps},
    std::{
        collections::HashMap,
        hash::{DefaultHasher, Hash, Hasher},
    },
};

/// Which blank nodes are in a fact, and a hash of everything else.
struct Shape {
    hash:   u64,
    /// The node at each place where a blank node is.
    places: Vec<usize>,
}

/// How many nodes of each side have a colour.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Count {
    left:  usize,
    right: usize,
}

impl Count {
    const fn is_even(self) -> bool { self.left == self.right }

    /// One node of each side: they correspond.
    const fn is_pair(self) -> bool { self.left == 1 && self.right == 1 }
}

/// The blank nodes of both sets, numbered together: first those of the left
/// set.
pub(super) struct Colours<'f> {
    facts:      Vec<Shape>,
    left_facts: usize,
    /// The facts around each node, without repeats.
    around:     Vec<Vec<usize>>,
    labels:     Vec<&'f BlankLabel>,
    left_nodes: usize,
    current:    Vec<usize>,
    counts:     Vec<Count>,
    /// Nodes that changed, with the colour that they had before.
    trail:      Vec<(usize, usize)>,
}

/// A state to go back to.
#[derive(Clone, Copy)]
pub(super) struct Mark {
    trail:   usize,
    colours: usize,
}

impl<'f> Colours<'f> {
    /// Colours the nodes until no colour splits any more.
    pub(super) fn new(
        left: impl IntoIterator<Item = &'f Fact>,
        right: impl IntoIterator<Item = &'f Fact>,
        steps: &mut Steps,
    ) -> Result<Self, ComparisonError> {
        let mut all = Self {
            facts:      Vec::new(),
            left_facts: 0,
            around:     Vec::new(),
            labels:     Vec::new(),
            left_nodes: 0,
            current:    Vec::new(),
            counts:     Vec::new(),
            trail:      Vec::new(),
        };
        all.add(left);
        (all.left_facts, all.left_nodes) = (all.facts.len(), all.labels.len());
        all.add(right);
        let nodes = all.labels.len();
        all.current = vec![0; nodes];
        all.counts = vec![Count {
            left:  all.left_nodes,
            right: nodes - all.left_nodes,
        }];
        all.refine((0..nodes).collect(), steps)?;
        // Nobody goes back to before this.
        all.trail.clear();
        Ok(all)
    }

    fn add(&mut self, facts: impl IntoIterator<Item = &'f Fact>) {
        let mut numbers: HashMap<&'f BlankLabel, usize> = HashMap::new();
        for fact in facts {
            let mut places = Vec::new();
            let mut hash = DefaultHasher::new();
            fact.graph.is_some().hash(&mut hash);
            for term in fact.terms() {
                Self::hash_shape(term, &mut hash);
                term.for_each_blank(&mut |label| {
                    places.push(*numbers.entry(label).or_insert_with(|| {
                        self.labels.push(label);
                        self.around.push(Vec::new());
                        self.labels.len() - 1
                    }));
                });
            }
            for &node in &places {
                if self.around[node].last() != Some(&self.facts.len()) {
                    self.around[node].push(self.facts.len());
                }
            }
            self.facts.push(Shape { hash: hash.finish(), places });
        }
    }

    fn hash_shape(term: &Term, hasher: &mut DefaultHasher) {
        match term {
            Term::Blank(_) => 0_u8.hash(hasher),
            Term::Triple(triple) => {
                1_u8.hash(hasher);
                triple
                    .terms()
                    .for_each(|term| Self::hash_shape(term, hasher));
            },
            Term::Iri(_) | Term::Literal(_) => (2_u8, term).hash(hasher),
        }
    }

    /// Splits colours, starting around the nodes that just got a new one. False
    /// as soon as a split leaves more nodes on one side; the rest is still
    /// split, so that a difference can be shown.
    fn refine(
        &mut self,
        mut changed: Vec<usize>,
        steps: &mut Steps,
    ) -> Result<bool, ComparisonError> {
        let mut even = true;
        while !changed.is_empty() {
            let mut facts: Vec<usize> = changed
                .iter()
                .flat_map(|&node| self.around[node].iter().copied())
                .collect();
            facts.sort_unstable();
            facts.dedup();
            let mut looks: HashMap<usize, u64> = HashMap::new();
            for fact in facts {
                let fact = &self.facts[fact];
                steps.take(fact.places.len())?;
                for &node in &fact.places {
                    let look =
                        fact.places.iter().fold(fact.hash, |hash, &other| {
                            let colour = self.seen_colour(other);
                            mix(mix(hash, colour), u64::from(other == node))
                        });
                    // A sum, because the facts have no order.
                    let sum = looks.entry(node).or_default();
                    *sum = sum.wrapping_add(mix(look, 0));
                }
            }
            let mut looks: Vec<(usize, u64, usize)> = looks
                .into_iter()
                .map(|(node, look)| (self.current[node], look, node))
                .collect();
            looks.sort_unstable();
            changed.clear();
            for class in looks.chunk_by(|a, b| a.0 == b.0) {
                even &= self.split(class, &mut changed);
            }
        }
        Ok(even)
    }

    /// The colour as the nodes around it see it. All nodes that are too many on
    /// one side look the same. So one difference doesn't spread over the whole
    /// set, and a message can show where it is.
    fn seen_colour(&self, node: usize) -> u64 {
        let colour = self.current[node];
        if self.counts[colour].is_even() {
            colour as u64
        } else {
            u64::MAX
        }
    }

    /// Splits one colour by what its nodes see. The nodes that saw nothing new
    /// keep it, or else the largest part.
    fn split(
        &mut self,
        class: &[(usize, u64, usize)],
        changed: &mut Vec<usize>,
    ) -> bool {
        let colour = class[0].0;
        let count = self.counts[colour];
        let parts: Vec<_> = class.chunk_by(|a, b| a.1 == b.1).collect();
        let keeps = if class.len() < count.left + count.right {
            None
        } else {
            (0..parts.len()).max_by_key(|&part| parts[part].len())
        };
        let mut even = true;
        for (number, part) in parts.into_iter().enumerate() {
            if Some(number) == keeps {
                continue;
            }
            let new = self.new_colour();
            for &(_, _, node) in part {
                self.paint(node, new);
                changed.push(node);
            }
            even &= self.counts[new].is_even();
        }
        even && self.counts[colour].is_even()
    }

    fn new_colour(&mut self) -> usize {
        self.counts.push(Count::default());
        self.counts.len() - 1
    }

    fn paint(&mut self, node: usize, colour: usize) {
        let old = std::mem::replace(&mut self.current[node], colour);
        self.trail.push((node, old));
        self.recount(node, old, colour);
    }

    fn recount(&mut self, node: usize, from: usize, to: usize) {
        if node < self.left_nodes {
            self.counts[from].left -= 1;
            self.counts[to].left += 1;
        } else {
            self.counts[from].right -= 1;
            self.counts[to].right += 1;
        }
    }

    pub(super) const fn mark(&self) -> Mark {
        Mark {
            trail:   self.trail.len(),
            colours: self.counts.len(),
        }
    }

    pub(super) fn go_back(&mut self, mark: Mark) {
        for (node, old) in self.trail.split_off(mark.trail).into_iter().rev() {
            let new = std::mem::replace(&mut self.current[node], old);
            self.recount(node, new, old);
        }
        self.counts.truncate(mark.colours);
    }

    /// Lets two nodes correspond. False if that can't be.
    pub(super) fn pair(
        &mut self,
        left: usize,
        right: usize,
        steps: &mut Steps,
    ) -> Result<bool, ComparisonError> {
        let colour = self.new_colour();
        self.paint(left, colour);
        self.paint(right, colour);
        self.refine(vec![left, right], steps)
    }

    /// Whether both sides have the same number of nodes of each colour.
    pub(super) fn is_even(&self) -> bool {
        self.counts.iter().all(|count| count.is_even())
    }

    pub(super) fn is_left(&self, node: usize) -> bool { node < self.left_nodes }

    pub(super) const fn nodes(&self) -> usize { self.labels.len() }

    pub(super) fn colour(&self, node: usize) -> usize { self.current[node] }

    /// The label and colour of each node: first of the left side, then of the
    /// right.
    pub(super) fn sides(
        &self,
    ) -> [impl Iterator<Item = (&'f BlankLabel, usize)>; 2] {
        let side = |nodes: std::ops::Range<usize>| {
            nodes.map(|node| (self.labels[node], self.current[node]))
        };
        [
            side(0..self.left_nodes),
            side(self.left_nodes..self.labels.len()),
        ]
    }

    /// Whether it is clear by now what the node corresponds to: it is the only
    /// one of its colour, or it touches only such nodes. Nodes of the second
    /// kind can be exchanged when they have the same colour.
    pub(super) fn is_settled(&self, node: usize) -> bool {
        self.is_pair(node) ||
            self.neighbours(node).all(|other| self.is_pair(other))
    }

    fn is_pair(&self, node: usize) -> bool {
        self.counts[self.current[node]].is_pair()
    }

    /// The other nodes in the facts around a node, with repeats.
    pub(super) fn neighbours(
        &self,
        node: usize,
    ) -> impl Iterator<Item = usize> {
        self.around[node]
            .iter()
            .flat_map(|&fact| self.facts[fact].places.iter().copied())
            .filter(move |&other| other != node)
    }

    /// The facts of each side around the nodes that are too many: of each
    /// colour as many as the other side has less. Numbers in the order in
    /// which the facts came.
    pub(super) fn odd_facts(&self) -> [Vec<usize>; 2] {
        let mut surplus: Vec<Count> = self
            .counts
            .iter()
            .map(|count| {
                Count {
                    left:  count.left.saturating_sub(count.right),
                    right: count.right.saturating_sub(count.left),
                }
            })
            .collect();
        let mut odd = [Vec::new(), Vec::new()];
        for (node, &colour) in self.current.iter().enumerate() {
            let (side, left_over, first) = if self.is_left(node) {
                (0, &mut surplus[colour].left, 0)
            } else {
                (1, &mut surplus[colour].right, self.left_facts)
            };
            if *left_over > 0 {
                *left_over -= 1;
                odd[side]
                    .extend(self.around[node].iter().map(|fact| fact - first));
            }
        }
        for side in &mut odd {
            side.sort_unstable();
            side.dedup();
        }
        odd
    }
}

/// Mixes a number into a hash (the last steps of `SplitMix64`).
const fn mix(hash: u64, value: u64) -> u64 {
    let mut x =
        hash.rotate_left(23) ^ value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}
