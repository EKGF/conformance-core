//! Tests of the search for a goal and of the comparison of sets.

use {super::*, std::fmt::Write as _};

async fn facts(text: &str) -> Vec<Fact> {
    let mut reader = FactReader::new(text.as_bytes(), FactSyntax::NQuads);
    let mut facts = Vec::new();
    while let Some(fact) = reader.next().await.unwrap() {
        facts.push(fact);
    }
    facts
}

/// Short lines: `a p b` becomes `<urn:a> <urn:p> <urn:b> .` and `_:x` stays.
fn long(text: &str) -> String {
    text.split(';').filter(|line| !line.trim().is_empty()).fold(
        String::new(),
        |mut all, line| {
            for term in line.split_whitespace() {
                let plain = term.starts_with("_:") ||
                    term.starts_with('"') ||
                    term.contains('<');
                let written = if plain {
                    term.to_owned()
                } else {
                    format!("<urn:{term}>")
                };
                write!(all, "{written} ").unwrap();
            }
            all + ".\n"
        },
    )
}

async fn search(
    given: &str,
    goal: &str,
    limit: ComparisonLimit,
) -> Result<GoalResult, ComparisonError> {
    let mut search = GoalSearch::new(facts(&long(goal)).await, limit);
    for fact in facts(&long(given)).await {
        search.see(&fact)?;
    }
    search.finish()
}

async fn follows(given: &str, goal: &str) -> bool {
    search(given, goal, ComparisonLimit::default())
        .await
        .unwrap() ==
        GoalResult::Found
}

async fn set(text: &str) -> FactSet {
    let mut set = FactSet::new(ComparisonLimit::default());
    for fact in facts(text).await {
        set.insert(fact).unwrap();
    }
    set
}

async fn compare(left: &str, right: &str) -> Comparison {
    set(&long(left))
        .await
        .compare(&set(&long(right)).await)
        .unwrap()
}

async fn same(left: &str, right: &str) -> bool {
    let there = compare(left, right).await == Comparison::Same;
    let back = compare(right, left).await == Comparison::Same;
    assert_eq!(there, back, "the comparison depends on the order");
    there
}

#[tokio::test]
async fn a_goal_without_blank_nodes_must_be_there() {
    assert!(follows("a p b; b p c", "b p c").await);
    assert!(!follows("a p b", "b p a").await);
    assert!(follows("a p b", "").await);
    assert!(!follows("", "a p b").await);
    assert!(!follows("a p b g", "a p b").await);
    assert!(!follows("a p b", "a p b g").await);
}

#[tokio::test]
async fn a_blank_node_has_one_meaning() {
    assert!(follows("a p b; b q c", "a p _:x; _:x q c").await);
    assert!(!follows("a p b; d q c", "a p _:x; _:x q c").await);
    assert!(follows("a p a", "_:x p _:x").await);
    assert!(!follows("a p b", "_:x p _:x").await);
}

#[tokio::test]
async fn two_blank_nodes_may_mean_the_same() {
    assert!(follows("a p b", "a p _:x; a p _:y").await);
}

#[tokio::test]
async fn labels_of_goal_and_facts_are_apart() {
    assert!(follows("_:x p b; a p _:x", "_:y p b").await);
    assert!(!follows("_:x p b", "a p _:x; _:x p b").await);
    assert!(follows("_:b p c", "_:a p c; _:b p c").await);
}

#[tokio::test]
async fn a_blank_node_can_mean_a_literal_or_a_graph() {
    assert!(follows("a p \"1\"", "a p _:x").await);
    assert!(follows("a p b g", "a p b _:g").await);
    assert!(
        follows(
            "a p <<(<urn:s><urn:t>_:o)>>",
            "a p <<(_:x<urn:t>_:y)>>"
        )
        .await
    );
    assert!(
        !follows(
            "a p <<(<urn:s><urn:t><urn:o>)>>",
            "a p <<(_:x<urn:t>_:x)>>"
        )
        .await
    );
}

#[tokio::test]
async fn a_wrong_first_choice_is_taken_back() {
    let given = "a p b1; a p b2; a p b3; b1 q c1; b2 q c2; b3 q c3; c3 r d";
    assert!(follows(given, "a p _:x; _:x q _:y; _:y r _:z").await);
    assert!(!follows(given, "a p _:x; _:x q _:y; _:y r c1").await);
}

#[tokio::test]
async fn the_missing_part_is_named() {
    let result = search(
        "a p b",
        "a p _:x; a p c; _:y q _:z",
        ComparisonLimit::default(),
    )
    .await;
    let GoalResult::Missing(missing) = result.unwrap() else {
        panic!()
    };
    assert_eq!(missing.len(), 2, "{missing:?}");
}

#[tokio::test]
async fn long_chains_are_no_problem() {
    let chain = |label: &str, length: usize| {
        (0..length).fold(String::new(), |mut all, n| {
            write!(all, "{label}{n} p {label}{}; ", n + 1).unwrap();
            all
        })
    };
    assert!(follows(&chain("n", 500), &chain("_:n", 500)).await);
    assert!(same(&chain("_:a", 2000), &chain("_:b", 2000)).await);
}

/// Every node of `size` goes to every other one, unless both are in one of
/// `parts` groups.
fn network(label: &str, size: usize, parts: usize) -> String {
    let mut all = String::new();
    for a in 0..size {
        for b in (0..size).filter(|b| b % parts != a % parts) {
            write!(all, "{label}{a} p {label}{b}; ").unwrap();
        }
    }
    all
}

#[tokio::test]
async fn a_search_that_explodes_stops_with_an_error() {
    // Ten nodes that all touch each other don't exist in a network of nine
    // groups.
    let limit =
        ComparisonLimit { steps: 200_000, ..ComparisonLimit::default() };
    let result = search(
        &network("n", 45, 9),
        &network("_:n", 10, 10),
        limit,
    )
    .await;
    assert_eq!(
        result,
        Err(ComparisonError::Steps { limit: 200_000 })
    );
    // Something else that is missing is missing anyway.
    for more in ["; a q b", "; _:q q b", "; a p _:n10; _:n10 q b"] {
        let goal = network("_:n", 10, 10) + more;
        let result = search(&network("n", 45, 9), &goal, limit).await;
        assert!(
            matches!(result, Ok(GoalResult::Missing(_))),
            "{more}: {result:?}"
        );
    }
}

#[tokio::test]
async fn too_many_matches_stop_with_an_error() {
    let limit = ComparisonLimit { facts: 2, ..ComparisonLimit::default() };
    let result = search("a p b; a p c; a p d", "_:x p _:y", limit).await;
    assert_eq!(result, Err(ComparisonError::Facts { limit: 2 }));
    let mut set = FactSet::new(limit);
    let mut results = Vec::new();
    for fact in facts(&long("a p b; a p b; a p c; a p d")).await {
        results.push(set.insert(fact).is_ok());
    }
    assert_eq!(results, [true, true, true, false]);
}

#[tokio::test]
async fn sets_are_the_same_apart_from_labels() {
    assert!(same("a p _:x; _:x q _:y", "a p _:y; _:y q _:x").await);
    assert!(same("", "").await);
    assert!(!same("a p _:x; a p _:y", "a p _:x").await);
    assert!(!same("a p _:x", "a p b").await);
    assert!(!same("_:x p _:x", "_:x p _:y").await);
    assert!(!same("_:x p _:y", "_:x p _:y _:x").await);
    assert!(
        same(
            "a p <<(_:x<urn:q>_:y)>>; _:y r c",
            "a p <<(_:1<urn:q>_:2)>>; _:2 r c"
        )
        .await
    );
    assert!(
        !same(
            "a p <<(_:x<urn:q>_:y)>>; _:y r c",
            "a p <<(_:1<urn:q>_:2)>>; _:1 r c"
        )
        .await
    );
}

#[tokio::test]
async fn rings_that_look_alike_are_told_apart() {
    let ring = |label: &str, size: usize| {
        (0..size).fold(String::new(), |mut all, n| {
            let next = (n + 1) % size;
            write!(
                all,
                "{label}{n} p {label}{next}; {label}{next} p {label}{n}; "
            )
            .unwrap();
            all
        })
    };
    let two_threes = ring("_:a", 3) + &ring("_:b", 3);
    assert!(!same(&two_threes, &ring("_:c", 6)).await);
    assert!(same(&two_threes, &(ring("_:x", 3) + &ring("_:y", 3))).await);
}

/// Each node has one fact to a node like itself and one from such a node. Only
/// the comparison of the renamed facts shows where they lead.
#[tokio::test]
async fn a_node_that_leads_to_itself_is_no_ring_of_two() {
    let loops = "_:a p _:a; _:b p _:b";
    let ring = "_:a p _:b; _:b p _:a";
    assert!(!same(loops, ring).await);
    assert!(!same(ring, loops).await);
    assert!(same(loops, "_:x p _:x; _:y p _:y").await);
    assert!(same(ring, "_:x p _:y; _:y p _:x").await);
}

#[tokio::test]
async fn many_nodes_that_look_alike_are_no_problem() {
    let many = |label: &str| {
        (0..20_000).fold(String::new(), |mut all, n| {
            writeln!(all, "{label}{n} <urn:p> <urn:c> .").unwrap();
            all
        })
    };
    let (left, right) = (set(&many("_:a")).await, set(&many("_:b")).await);
    assert_eq!(left.compare(&right).unwrap(), Comparison::Same);
}

#[tokio::test]
async fn a_comparison_that_explodes_stops_with_an_error() {
    let limit = ComparisonLimit { steps: 50_000, ..ComparisonLimit::default() };
    let compare = async |left: &str, right: &str| {
        let mut sets = Vec::new();
        for (label, more) in [("_:a", left), ("_:b", right)] {
            let mut set = FactSet::new(limit);
            let text = network(label, 40, 20) + more;
            for fact in facts(&long(&text)).await {
                set.insert(fact).unwrap();
            }
            sets.push(set);
        }
        sets[0].compare(&sets[1])
    };
    let unknown = Err(ComparisonError::Steps { limit: 50_000 });
    assert_eq!(compare("", "").await, unknown);
    assert_eq!(compare("a q _:x", "a q _:y").await, unknown);
    // Some differences are certain without a search.
    for (left, right, sizes) in [
        ("a q b", "", (1, 0)),
        ("a q b", "a q c", (1, 1)),
        ("a q _:x", "", (1, 0)),
        ("a q _:x", "b q _:x", (1, 1)),
        ("_:x q _:x", "_:x q _:y", (1, 1)),
        ("a q _:x", "a q _:x; a q _:y", (0, 1)),
    ] {
        let Ok(Comparison::Different { missing, extra }) =
            compare(left, right).await
        else {
            panic!("{left} and {right} differ")
        };
        assert_eq!(
            (missing.len(), extra.len()),
            sizes,
            "{left} {right}"
        );
    }
}

#[tokio::test]
async fn the_difference_is_named() {
    let Comparison::Different { missing, extra } = compare(
        "a p b; _:x p c; _:y p d",
        "a p e; _:x p c; _:y p f",
    )
    .await
    else {
        panic!()
    };
    assert_eq!(
        (missing.len(), extra.len()),
        (2, 2),
        "{missing:?} {extra:?}"
    );
}
