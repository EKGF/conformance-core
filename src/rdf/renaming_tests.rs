//! Tests of the renaming on many small sets, against a search that tries
//! everything, and on large sets.

use {
    super::*,
    std::{collections::HashSet, fmt::Write as _},
};

/// A small generator, so that each run tries the same sets.
struct Numbers(u64);

impl Numbers {
    const fn below(&mut self, limit: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % limit
    }
}

type Edges = Vec<(u64, u64, u64)>;

async fn set(edges: &Edges, name: impl Fn(u64) -> u64) -> FactSet {
    let text = edges.iter().fold(String::new(), |mut all, &(a, p, b)| {
        writeln!(all, "_:n{} <urn:p{p}> _:n{} .", name(a), name(b)).unwrap();
        all
    });
    read(&text).await
}

async fn read(text: &str) -> FactSet {
    let mut reader = FactReader::new(text.as_bytes(), FactSyntax::NQuads)
        .places(TermPlaces::Generalized);
    let mut set = FactSet::new(ComparisonLimit::default());
    while let Some(fact) = reader.next().await.unwrap() {
        set.insert(fact).unwrap();
    }
    set
}

/// Every order of the numbers below `size`.
fn orders(size: u64) -> Vec<Vec<u64>> {
    (0..size).fold(vec![Vec::new()], |all, next| {
        all.iter()
            .flat_map(|order| {
                (0..=order.len()).map(move |place| {
                    let mut order = order.clone();
                    order.insert(place, next);
                    order
                })
            })
            .collect()
    })
}

fn by_trying_all(left: &Edges, right: &Edges, orders: &[Vec<u64>]) -> bool {
    let set = |edges: &Edges, order: &[u64]| -> HashSet<_> {
        let new = |n: u64| order[usize::try_from(n).unwrap()];
        edges.iter().map(|&(a, p, b)| (new(a), p, new(b))).collect()
    };
    let right: HashSet<_> = right.iter().copied().collect();
    orders.iter().any(|order| set(left, order) == right)
}

#[tokio::test]
async fn the_answer_is_that_of_a_search_that_tries_everything() {
    let mut numbers = Numbers(7);
    let orders = orders(5);
    let (mut same, mut different) = (0, 0);
    for round in 0..1500 {
        let count = 3 + numbers.below(5);
        let left: Edges = (0..count)
            .map(|_| {
                (
                    numbers.below(5),
                    numbers.below(2),
                    numbers.below(5),
                )
            })
            .collect();
        let order = &orders[usize::try_from(numbers.below(120)).unwrap()];
        let new = |n: u64| order[usize::try_from(n).unwrap()];
        let mut right: Edges =
            left.iter().map(|&(a, p, b)| (new(a), p, new(b))).collect();
        if round % 3 != 0 {
            right[0].2 = numbers.below(5);
        }
        // Nodes without an edge aren't in a set of facts, so every order of
        // five numbers covers all renamings.
        let expected = by_trying_all(&left, &right, &orders);
        let given = set(&left, |n| n)
            .await
            .compare(&set(&right, |n| n).await)
            .unwrap() ==
            Comparison::Same;
        assert_eq!(given, expected, "{left:?} {right:?}");
        if expected {
            same += 1;
        } else {
            different += 1;
        }
    }
    assert!(
        same > 500 && different > 300,
        "{same} {different}"
    );
}

/// Results that look alike, each with its own small tree of blank nodes.
fn trees(label: &str, count: usize, last: &str) -> String {
    (0..count).fold(String::new(), |mut all, n| {
        let end = if n + 1 == count { last } else { "c" };
        for (from, p, to) in [
            ("r", "has", "x"),
            ("r", "has", "y"),
            ("x", "next", "z"),
            ("y", "next", "w"),
        ] {
            writeln!(
                all,
                "_:{label}{from}{n} <urn:{p}> _:{label}{to}{n} ."
            )
            .unwrap();
        }
        writeln!(all, "_:{label}z{n} <urn:p> <urn:c> .").unwrap();
        writeln!(all, "_:{label}w{n} <urn:p> <urn:{end}> .").unwrap();
        all
    })
}

#[tokio::test]
async fn many_equal_trees_are_no_problem() {
    let left = read(&trees("a", 10_000, "c")).await;
    let right = read(&trees("b", 10_000, "c")).await;
    assert_eq!(left.compare(&right).unwrap(), Comparison::Same);
    let other = read(&trees("b", 10_000, "d")).await;
    let Comparison::Different { missing, extra } =
        left.compare(&other).unwrap()
    else {
        panic!()
    };
    assert!(
        !missing.is_empty() && missing.len() < 10,
        "{missing:?}"
    );
    assert!((1..20).contains(&extra.len()), "{}", extra.len());
}

/// A network of 12 nodes with three lines at each node. All nodes look alike
/// from nearby, but in the Frucht graph no two can be exchanged. So a wrong
/// first choice is only seen later, and must be taken back.
fn network(jumps: [i64; 12]) -> Edges {
    let mut edges = Edges::new();
    for (from, jump) in (0_i64..).zip(jumps) {
        for to in [from + 1, from + jump] {
            let ends = [from, to].map(|n| n.rem_euclid(12).unsigned_abs());
            edges.push((ends[0], 0, ends[1]));
            edges.push((ends[1], 0, ends[0]));
        }
    }
    edges
}

#[tokio::test]
async fn a_wrong_choice_is_taken_back() {
    let frucht = network([-5, -2, -4, 2, 5, -2, 2, 5, -2, -5, 4, 2]);
    let other = network([6; 12]);
    let left = set(&frucht, |n| n).await;
    // Each of these steps gives each node another number.
    for step in [1, 5, 7, 11] {
        for start in 0..12 {
            let new = |n: u64| (n * step + start) % 12;
            let right = set(&frucht, new).await;
            assert_eq!(left.compare(&right).unwrap(), Comparison::Same);
            let right = set(&other, new).await;
            assert_ne!(left.compare(&right).unwrap(), Comparison::Same);
        }
    }
}

/// A term with two to the power of `depth` blank nodes.
fn tree(depth: u32, label: &str, next: &mut u32) -> String {
    if depth == 0 {
        *next += 1;
        return format!("_:{label}{next}");
    }
    let subject = tree(depth - 1, label, next);
    let object = tree(depth - 1, label, next);
    format!("<<( {subject} <urn:p> {object} )>>")
}

/// A product can put thousands of blank nodes in one fact. Then the work must
/// not grow with the square of their number.
#[tokio::test]
async fn facts_with_many_blank_nodes_are_no_problem() {
    const DEPTH: u32 = 14;
    let limit =
        ComparisonLimit { steps: 100 << DEPTH, ..ComparisonLimit::default() };
    // Two facts that share half of their nodes. The other half of the first
    // one can be exchanged with that of the second.
    let facts = async |label: &str, end: &str| {
        let shared = tree(DEPTH, &format!("{label}s"), &mut 0);
        let mut text = String::new();
        for (own, end) in [("x", "c"), ("y", end)] {
            let own = format!("{label}{own}");
            let tree = tree(DEPTH, &own, &mut 0);
            writeln!(
                text,
                "<<( {shared} <urn:q> {tree} )>> <urn:p> <urn:o> ."
            )
            .unwrap();
            writeln!(text, "_:{own}9 <urn:p> <urn:{end}> .").unwrap();
        }
        let mut set = FactSet::new(limit);
        for fact in read(&text).await {
            set.insert(fact).unwrap();
        }
        set
    };
    let expected = facts("a", "c").await;
    // Far more than a busy computer needs. Without the counting, it takes
    // several minutes.
    let started = std::time::Instant::now();
    let same = expected.compare(&facts("b", "c").await);
    assert_eq!(same, Ok(Comparison::Same));
    let other = expected.compare(&facts("b", "d").await);
    assert!(matches!(other, Ok(Comparison::Different { .. })));
    assert!(
        started.elapsed().as_secs() < 100,
        "{:?}",
        started.elapsed()
    );
}
