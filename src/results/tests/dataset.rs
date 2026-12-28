//! What counts in the dataset after an update.

use {
    super::LIMIT,
    crate::{
        rdf::{Comparison, FactReader, FactSet, FactSyntax},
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
