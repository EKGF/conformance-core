//! What the runner finds in the things that a product gives.

use {
    super::*,
    crate::{
        rdf::{ComparisonError, FactReader, FactSet, FactSyntax, TermPlaces},
        results::{Expectation, ExpectedDataset, Finding, StatementAnswer},
    },
};

async fn facts(text: &str) -> FactSet {
    let mut reader = FactReader::new(text.as_bytes(), FactSyntax::NQuads)
        .places(TermPlaces::Generalized);
    let mut set = FactSet::new(LIMIT);
    while let Some(fact) = reader.next().await.unwrap() {
        set.insert(fact).unwrap();
    }
    set
}

const FACT: &str = "<urn:s> <urn:p> <urn:o> .\n";

/// `CONSTRUCT` gives one graph, and it has no name.
#[tokio::test]
async fn a_graph_has_no_facts_in_a_named_graph() {
    let expected = Expectation::Graph(facts(FACT).await);
    for (given, right) in [
        (FACT.to_owned(), true),
        (FACT.replace(" .", " <urn:g> ."), false),
        (FACT.replace(" .", " _:g ."), false),
        (
            FACT.to_owned() + &FACT.replace(" .", " <urn:g> ."),
            false,
        ),
    ] {
        let found = expected.judge(
            StatementAnswer::Facts,
            (facts(&given).await, b""),
            &RowRules::default(),
            LIMIT,
        );
        assert_eq!(
            matches!(found, Finding::Same { .. }),
            right,
            "{given}: {found:?}"
        );
    }
}

/// Nobody may take it for a pass, and it is no mistake of the product either.
#[tokio::test]
async fn too_many_steps_decide_nothing() {
    let few = ComparisonLimit { steps: 20, ..LIMIT };
    let ring: String = (0..40).fold(String::new(), |all, n| {
        all + &format!("_:n{n} <urn:p> _:n{} .\n", (n + 1) % 40)
    });
    let set = |label: &str| {
        let text = ring.replace("_:n", label);
        async move {
            let mut set = FactSet::new(few);
            for fact in facts(&text).await {
                set.insert(fact).unwrap();
            }
            set
        }
    };
    let mut dataset = ExpectedDataset::new(few);
    dataset.add(None, set("_:a").await).unwrap();
    for expected in [
        Expectation::Graph(set("_:a").await),
        Expectation::Dataset(dataset),
    ] {
        let found = expected.judge(
            StatementAnswer::Facts,
            (set("_:b").await, b""),
            &RowRules::default(),
            few,
        );
        assert!(
            matches!(found, Finding::NotDecided(_)),
            "{found:?}"
        );
    }
}

#[tokio::test]
async fn a_file_that_is_too_long_is_no_answer() {
    let given = StatementAnswer::text(tokio::io::repeat(b'a'))
        .await
        .unwrap();
    assert!(
        matches!(given, Err(ComparisonError::Text { .. })),
        "a part of it"
    );
}

/// CSV has no datatypes, so there a text can be a calculated number.
#[test]
fn a_calculated_value_in_a_file() {
    let decimal = "^^<http://www.w3.org/2001/XMLSchema#decimal>";
    for (format, expected, file, right) in [
        (
            ResultFormat::Csv,
            "\"2.0\"".to_owned(),
            "x\n2.00\n",
            true,
        ),
        (
            ResultFormat::Csv,
            "\"2.0\"".to_owned(),
            "x\n2.01\n",
            false,
        ),
        // CSV can't say that this is another datatype; TSV can.
        (
            ResultFormat::Csv,
            "\"2.0\"".to_owned(),
            "x\n2\n",
            true,
        ),
        (
            ResultFormat::Tsv,
            format!("\"2.0\"{decimal}"),
            "?x\n2\n",
            false,
        ),
        (
            ResultFormat::Tsv,
            format!("\"2.0\"{decimal}"),
            "?x\n2.00\n",
            true,
        ),
        // Here it is a text and nothing else.
        (
            ResultFormat::Tsv,
            "\"2.0\"".to_owned(),
            "?x\n\"2.00\"\n",
            false,
        ),
    ] {
        let result = QueryResult::Rows(rows("x", &[&[&expected]]));
        let found = Expectation::Written(format, result).judge(
            StatementAnswer::Written,
            (FactSet::new(LIMIT), file.as_bytes()),
            &rules(false, false, &["x"]),
            LIMIT,
        );
        let is_right = found == Finding::Same { other_spelling: true };
        assert_eq!(is_right, right, "{file}: {found:?}");
    }
}
