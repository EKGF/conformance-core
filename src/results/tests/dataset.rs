//! What counts in the dataset after an update.

use {
    super::LIMIT,
    crate::{
        rdf::{Comparison, ComparisonLimit, FactReader, FactSet, FactSyntax},
        results::ExpectedDataset,
    },
};

async fn facts(text: &str) -> FactSet {
    let mut reader = FactReader::new(text.as_bytes(), FactSyntax::NQuads);
    let mut set = FactSet::new(LIMIT);
    while let Some(fact) = reader.next().await.unwrap() {
        set.insert(fact).unwrap();
    }
    set
}

async fn is_right(expected: &[(Option<&str>, &str)], given: &str) -> bool {
    let mut dataset = ExpectedDataset::new(LIMIT);
    for (graph, text) in expected {
        let graph = graph.map(|graph| graph.parse().unwrap());
        dataset.add(graph.as_ref(), facts(text).await).unwrap();
    }
    dataset.compare(facts(given).await).unwrap() == Comparison::Same
}

const ONE: &str = "_:a <urn:p> <urn:o> .\n";

#[tokio::test]
async fn each_graph_must_be_there() {
    let expected = [(None, ONE), (Some("urn:g"), ONE)];
    let right = "_:x <urn:p> <urn:o> .\n_:y <urn:p> <urn:o> <urn:g> .\n";
    assert!(is_right(&expected, right).await);
    // Two documents can't say that a blank node is in both graphs, so nobody
    // can blame a product for it.
    assert!(is_right(&expected, &right.replace("_:y", "_:x")).await);
    for wrong in [
        "_:x <urn:p> <urn:o> .\n".to_owned(),
        right.replace("urn:g", "urn:h"),
        right.to_owned() + "<urn:s> <urn:p> <urn:o> <urn:h> .\n",
        right.to_owned() + "<urn:s> <urn:p> <urn:o> .\n",
        String::new(),
    ] {
        assert!(!is_right(&expected, &wrong).await, "{wrong}");
    }
    assert!(is_right(&[], "").await);
    assert!(!is_right(&[], ONE).await);
    // A graph without facts can't be seen.
    assert!(is_right(&[(Some("urn:g"), "")], "").await);
}

/// One document is about the graphs g and h, and the other one about g. So h
/// belongs to what is compared with both.
#[tokio::test]
async fn documents_that_share_a_graph_keep_their_other_graphs() {
    let both = "_:a <urn:p> <urn:o> <urn:g> .\n_:a <urn:p> <urn:o> <urn:h> .\n";
    let more = "<urn:s> <urn:p> <urn:o> .\n";
    let expected = [(None, both), (Some("urn:g"), more)];
    let given = both.to_owned() + "<urn:s> <urn:p> <urn:o> <urn:g> .\n";
    for expected in [expected, [expected[1], expected[0]]] {
        assert!(is_right(&expected, &given).await);
        let other = given.replace(
            "_:a <urn:p> <urn:o> <urn:h>",
            "_:b <urn:p> <urn:o> <urn:h>",
        );
        assert!(!is_right(&expected, &other).await);
        assert!(!is_right(&expected, &given.replace("urn:h", "urn:i")).await);
    }
}

/// A search that takes too long in one graph hides nothing in the others.
#[tokio::test]
async fn a_certain_difference_in_one_graph_is_found() {
    let ring: String = (0..40).fold(String::new(), |all, n| {
        all + &format!("_:n{n} <urn:p> _:n{} .\n", (n + 1) % 40)
    });
    let few = ComparisonLimit { steps: 50, ..LIMIT };
    let mut dataset = ExpectedDataset::new(few);
    dataset.add(None, facts(&ring).await).unwrap();
    let graph = "urn:g".parse().unwrap();
    dataset.add(Some(&graph), facts(ONE).await).unwrap();
    let right = ring.clone() + "_:y <urn:p> <urn:o> <urn:g> .\n";
    assert!(dataset.compare(facts(&right).await).is_err());
    for wrong in [
        ring.clone(),
        ring.clone() + "_:y <urn:p> <urn:q> <urn:g> .\n",
        right.clone() + "<urn:s> <urn:p> <urn:o> .\n",
        right.clone() + "<urn:s> <urn:p> <urn:o> <urn:h> .\n",
        right.clone() + "<urn:s> <urn:p> <urn:o> _:h .\n",
    ] {
        let given = dataset.compare(facts(&wrong).await).unwrap();
        assert!(
            matches!(given, Comparison::Different { .. }),
            "{given:?}"
        );
    }
}

/// One document with two graphs says it, and then it counts.
#[tokio::test]
async fn one_document_has_one_mapping() {
    let both = "_:a <urn:p> <urn:o> .\n_:a <urn:p> <urn:o> <urn:g> .\n";
    assert!(is_right(&[(None, both)], &both.replace("_:a", "_:z")).await);
    let apart = "_:x <urn:p> <urn:o> .\n_:y <urn:p> <urn:o> <urn:g> .\n";
    assert!(!is_right(&[(None, both)], apart).await);
}

/// The same label in two documents is two nodes, also in one graph.
#[tokio::test]
async fn two_documents_for_one_graph_are_merged() {
    let expected = [
        (Some("urn:g"), ONE),
        (Some("urn:g"), "_:a <urn:q> <urn:o> .\n"),
    ];
    let node =
        |name: &str, p: &str| format!("_:{name} <urn:{p}> <urn:o> <urn:g> .\n");
    assert!(is_right(&expected, &(node("x", "p") + &node("y", "q"))).await);
    assert!(!is_right(&expected, &(node("x", "p") + &node("x", "q"))).await);
}

/// A graph whose name is a blank node has no name that says anything, but it is
/// not the default graph and nobody forgets it.
#[tokio::test]
async fn a_graph_with_a_blank_name_counts() {
    let default = "<urn:s> <urn:p> <urn:o> .\n";
    let blank = "<urn:s> <urn:p> <urn:o> _:g .\n";
    assert!(is_right(&[(None, blank)], &blank.replace("_:g", "_:h")).await);
    assert!(!is_right(&[(None, blank)], default).await);
    assert!(!is_right(&[(None, default)], blank).await);
    assert!(!is_right(&[(None, default)], &format!("{default}{blank}")).await);
    // It is not the default graph, so another document has its own mapping.
    let expected = [(None, ONE), (None, "_:a <urn:p> <urn:o> _:g .\n")];
    let given = "_:x <urn:p> <urn:o> .\n_:x <urn:p> <urn:o> _:h .\n";
    assert!(is_right(&expected, given).await);
}
