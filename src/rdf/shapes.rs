//! Facts without the names of their blank nodes.

use {
    super::{BlankLabel, Fact, Term},
    std::{
        collections::HashMap,
        hash::{DefaultHasher, Hash, Hasher},
    },
};

/// What a fact says besides the names of its blank nodes: all other terms, the
/// places of the blank nodes, and which of these are the same one.
///
/// Renaming never changes it. So two sets with other shapes, or with another
/// number of facts of one shape, are certainly different, without a search.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Shape(u64);

impl Shape {
    fn of(fact: &Fact) -> Self {
        let mut hasher = DefaultHasher::new();
        let mut names = HashMap::new();
        fact.graph.is_some().hash(&mut hasher);
        for term in fact.terms() {
            Self::add(term, &mut names, &mut hasher);
        }
        Self(hasher.finish())
    }

    fn add<'f>(
        term: &'f Term,
        names: &mut HashMap<&'f BlankLabel, usize>,
        hasher: &mut DefaultHasher,
    ) {
        match term {
            Term::Blank(label) => {
                let next = names.len();
                (0_u8, *names.entry(label).or_insert(next)).hash(hasher);
            },
            Term::Triple(triple) => {
                1_u8.hash(hasher);
                for term in triple.terms() {
                    Self::add(term, names, hasher);
                }
            },
            Term::Iri(_) | Term::Literal(_) => (2_u8, term).hash(hasher),
        }
    }
}

/// The facts of each side whose shape is there more often than on the other
/// side, as many as are too many. Numbers in the order in which they came.
pub(super) fn odd_shapes(left: &[&Fact], right: &[&Fact]) -> [Vec<usize>; 2] {
    let mut all: HashMap<Shape, [Vec<usize>; 2]> = HashMap::new();
    for (side, facts) in [left, right].into_iter().enumerate() {
        for (number, fact) in facts.iter().enumerate() {
            all.entry(Shape::of(fact)).or_default()[side].push(number);
        }
    }
    let mut odd = [Vec::new(), Vec::new()];
    for [left, right] in all.into_values() {
        let both = left.len().min(right.len());
        odd[0].extend_from_slice(&left[both..]);
        odd[1].extend_from_slice(&right[both..]);
    }
    for side in &mut odd {
        side.sort_unstable();
    }
    odd
}
