//! Finds a one-to-one renaming of blank nodes between two sets of facts.
//!
//! Every blank node gets a colour: a number that depends on the facts around
//! it, then on the colours around it, and so on. Nodes that correspond always
//! have the same colour. Where several nodes share a colour, one is tried
//! after the other. A colour is a hash, so two different nodes can share one
//! by accident. That costs time and never a wrong answer, because a renaming
//! is compared fact by fact before it counts.

use {
    super::{
        BlankLabel,
        ComparisonError,
        Fact,
        Term,
        TripleTerm,
        limit::Steps,
    },
    std::{
        collections::{HashMap, HashSet},
        hash::{DefaultHasher, Hash, Hasher},
    },
};

/// The facts of the left and of the right set that don't fit.
type Unmatched = (Vec<Fact>, Vec<Fact>);

/// A fact, prepared for many rounds.
struct Numbered<'f> {
    fact:   &'f Fact,
    /// A hash of everything except which blank nodes are in it.
    shape:  u64,
    /// The node at each place where a blank node is.
    places: Vec<usize>,
}

/// The blank nodes of both sets, numbered together: first those of the left
/// set.
pub(super) struct Colours<'f> {
    left:       &'f [Fact],
    right:      &'f [Fact],
    /// The nodes of each fact, first the facts of the left set.
    facts:      Vec<Numbered<'f>>,
    labels:     Vec<&'f BlankLabel>,
    left_nodes: usize,
    /// Nodes that never share a fact with another blank node. Those with the
    /// same colour can be exchanged, so any order is right.
    alone:      Vec<bool>,
}

/// A choice between nodes that look the same.
struct Attempt {
    colours:  Vec<u64>,
    node:     usize,
    partners: Vec<usize>,
}

/// What the colours say.
enum State {
    /// Some colour has more nodes on one side.
    Unequal,
    /// A node and the nodes that it can correspond to.
    Open(usize, Vec<usize>),
    /// Every node has one partner. Pairs of a left and a right node.
    Settled(Vec<(usize, usize)>),
}

impl<'f> Colours<'f> {
    pub(super) fn new(left: &'f [Fact], right: &'f [Fact]) -> Self {
        let mut all = Self {
            left,
            right,
            facts: Vec::new(),
            labels: Vec::new(),
            left_nodes: 0,
            alone: Vec::new(),
        };
        all.add(left);
        all.left_nodes = all.labels.len();
        all.add(right);
        all
    }

    fn add(&mut self, facts: &'f [Fact]) {
        let mut numbers: HashMap<&'f BlankLabel, usize> = HashMap::new();
        for fact in facts {
            let mut places = Vec::new();
            let mut shape = DefaultHasher::new();
            fact.graph.is_some().hash(&mut shape);
            for term in fact.terms() {
                Self::hash_shape(term, &mut shape);
                term.for_each_blank(&mut |label| {
                    places.push(*numbers.entry(label).or_insert_with(|| {
                        self.labels.push(label);
                        self.alone.push(true);
                        self.labels.len() - 1
                    }));
                });
            }
            if places.iter().any(|node| *node != places[0]) {
                for &node in &places {
                    self.alone[node] = false;
                }
            }
            self.facts
                .push(Numbered { fact, shape: shape.finish(), places });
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

    /// None if a renaming exists. Otherwise the facts of each side that don't
    /// fit.
    pub(super) fn difference(
        &self,
        steps: &mut Steps,
    ) -> Result<Option<Unmatched>, ComparisonError> {
        let first = self.refine(vec![0; self.labels.len()], steps)?;
        if self.left.len() != self.right.len() {
            return Ok(Some(self.unequal(&first)));
        }
        let mut attempts: Vec<Attempt> = Vec::new();
        let mut colours = first.clone();
        loop {
            match self.state(&colours) {
                State::Settled(pairs) => {
                    steps.take(self.left.len())?;
                    if self.is_renaming(&pairs) {
                        return Ok(None);
                    }
                },
                State::Open(node, partners) => {
                    attempts.push(Attempt { colours, node, partners });
                },
                State::Unequal => {},
            }
            // Try the next partner of the last open choice.
            let mark = attempts.len() as u64;
            let Some((attempt, partner)) = Self::next_partner(&mut attempts)
            else {
                return Ok(Some(self.unequal(&first)));
            };
            let mut next = attempt.colours.clone();
            let colour = mix(mix(next[partner], mark), 1);
            next[attempt.node] = colour;
            next[partner] = colour;
            colours = self.refine(next, steps)?;
        }
    }

    fn next_partner(attempts: &mut Vec<Attempt>) -> Option<(&Attempt, usize)> {
        while attempts
            .last()
            .is_some_and(|attempt| attempt.partners.is_empty())
        {
            attempts.pop();
        }
        let attempt = attempts.last_mut()?;
        let partner = attempt.partners.pop()?;
        Some((attempt, partner))
    }

    /// Mixes the colours around each node into its own, until no colour splits
    /// any more.
    fn refine(
        &self,
        mut colours: Vec<u64>,
        steps: &mut Steps,
    ) -> Result<Vec<u64>, ComparisonError> {
        let mut different = Self::count(&colours);
        loop {
            steps.take(self.facts.len())?;
            let mut around = vec![0_u64; colours.len()];
            for fact in &self.facts {
                for &node in &fact.places {
                    let look =
                        fact.places.iter().fold(fact.shape, |hash, &other| {
                            mix(
                                mix(hash, colours[other]),
                                u64::from(other == node),
                            )
                        });
                    // A sum, because the facts have no order.
                    around[node] = around[node].wrapping_add(mix(look, 0));
                }
            }
            for (colour, around) in colours.iter_mut().zip(around) {
                *colour = mix(*colour, around);
            }
            let now = Self::count(&colours);
            if now == different {
                return Ok(colours);
            }
            different = now;
        }
    }

    fn count(colours: &[u64]) -> usize {
        let mut sorted = colours.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        sorted.len()
    }

    /// The left and right nodes of each colour.
    fn classes(
        &self,
        colours: &[u64],
    ) -> HashMap<u64, (Vec<usize>, Vec<usize>)> {
        let mut classes: HashMap<u64, (Vec<usize>, Vec<usize>)> =
            HashMap::new();
        for (node, &colour) in colours.iter().enumerate() {
            let class = classes.entry(colour).or_default();
            if node < self.left_nodes {
                class.0.push(node);
            } else {
                class.1.push(node);
            }
        }
        classes
    }

    fn state(&self, colours: &[u64]) -> State {
        let mut pairs = Vec::new();
        let mut open: Option<(usize, Vec<usize>)> = None;
        for (left, right) in self.classes(colours).into_values() {
            if left.len() != right.len() {
                return State::Unequal;
            }
            if left.len() == 1 ||
                left.iter().chain(&right).all(|&node| self.alone[node])
            {
                pairs.extend(left.into_iter().zip(right));
            } else {
                // The smallest class, and of those the first, so that runs are
                // alike.
                let key = (right.len(), left[0]);
                if open
                    .as_ref()
                    .is_none_or(|(node, others)| key < (others.len(), *node))
                {
                    open = Some((left[0], right));
                }
            }
        }
        open.map_or(State::Settled(pairs), |(node, partners)| {
            State::Open(node, partners)
        })
    }

    /// Whether the left facts, renamed, are the right facts. Both have the same
    /// number.
    fn is_renaming(&self, pairs: &[(usize, usize)]) -> bool {
        let names: HashMap<_, _> = pairs
            .iter()
            .map(|&(left, right)| (self.labels[left], self.labels[right]))
            .collect();
        let right: HashSet<&Fact> = self.right.iter().collect();
        self.left.iter().all(|fact| {
            let renamed = Fact {
                subject:   Self::rename(&fact.subject, &names),
                predicate: Self::rename(&fact.predicate, &names),
                object:    Self::rename(&fact.object, &names),
                graph:     fact
                    .graph
                    .as_ref()
                    .map(|graph| Self::rename(graph, &names)),
            };
            right.contains(&renamed)
        })
    }

    fn rename(term: &Term, names: &HashMap<&BlankLabel, &BlankLabel>) -> Term {
        match term {
            Term::Blank(label) => {
                Term::Blank((*names.get(label).unwrap_or(&label)).clone())
            },
            Term::Triple(triple) => {
                Term::Triple(Box::new(TripleTerm {
                    subject:   Self::rename(&triple.subject, names),
                    predicate: Self::rename(&triple.predicate, names),
                    object:    Self::rename(&triple.object, names),
                }))
            },
            Term::Iri(_) | Term::Literal(_) => term.clone(),
        }
    }

    /// The facts whose nodes have a colour that the other side has less or more
    /// often, or all facts when the colours alone show no difference.
    fn unequal(&self, colours: &[u64]) -> Unmatched {
        let classes = self.classes(colours);
        let odd = |fact: &&Numbered<'_>| {
            fact.places.iter().any(|&node| {
                classes
                    .get(&colours[node])
                    .is_some_and(|(left, right)| left.len() != right.len())
            })
        };
        let (left, right) = self.facts.split_at(self.left.len());
        let pick = |facts: &[Numbered<'_>]| -> Vec<Fact> {
            facts
                .iter()
                .filter(odd)
                .map(|numbered| numbered.fact.clone())
                .collect()
        };
        match (pick(left), pick(right)) {
            (left, right) if left.is_empty() && right.is_empty() => {
                (self.left.to_vec(), self.right.to_vec())
            },
            found => found,
        }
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
