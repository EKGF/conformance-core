//! Results that name a blank node of the input, new facts and nodes.

use super::*;

/// Two shapes without a name. The report is about the second one.
const INPUT: &str = "
    :a :p 'x DATA
    _:s1 sh:nodeKind sh:IRI SHAPES
    _:s1 sh:path :p SHAPES
    _:s2 sh:nodeKind sh:BlankNode SHAPES
    _:s2 sh:path :p SHAPES
";
const ABOUT: &str = "
    _:r type sh:ValidationReport
    _:r sh:conforms false
    _:r sh:result _:1
    _:1 sh:focusNode :a
    _:1 sh:sourceShape _:s2
";

fn unchecked(verdict: Result<Verdict, ResultError>) -> String {
    match verdict {
        Ok(Verdict::Same { unchecked: Some(why) }) => why,
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn a_blank_node_of_the_input_is_a_certain_one() {
    let kind = ResultKind::Report;
    let expected = format!("{ABOUT}{INPUT}");
    let renamed = expected.replace("_:s1", "_:z").replace("_:s2", "_:s1");
    assert!(is_same(kind, &expected, &renamed).await);
    let wrong = ABOUT.replace("_:s2", "_:s1") + INPUT;
    assert_eq!(
        compare(kind, &expected, &wrong).await,
        Ok(Verdict::Different(
            "it has another blank node of the input than the expected one"
                .to_owned()
        ))
    );
    // A node that is not from the input is another node too.
    let fresh = ABOUT.replace("_:s2", "_:new") + INPUT;
    assert!(!is_same(kind, &expected, &fresh).await);
}

#[tokio::test]
async fn without_the_input_the_report_says_that_nobody_looked() {
    let kind = ResultKind::Report;
    let expected = format!("{ABOUT}{INPUT}");
    let why = unchecked(compare(kind, &expected, ABOUT).await);
    assert!(
        why.contains("did not give its input back"),
        "{why}"
    );
    let other = expected.replace(":a :p 'x DATA", ":a :p 'y DATA");
    let why = unchecked(compare(kind, &expected, &other).await);
    assert!(why.contains("another input"), "{why}");
    // When it doesn't matter, nothing is said.
    assert!(is_same(kind, ABOUT, &expected).await);
}

#[tokio::test]
async fn one_document_for_data_and_shapes_needs_no_second_graph() {
    let expected = format!("{ABOUT}{}", INPUT.replace("SHAPES", "DATA"));
    let twice = format!("{expected}{INPUT}");
    assert!(is_same(ResultKind::Report, &expected, &expected).await);
    assert!(is_same(ResultKind::Report, &expected, &twice).await);
}

#[tokio::test]
async fn a_copied_constraint_is_no_mistake() {
    let about = |constraint: &str| {
        format!("{ABOUT}_:1 sh:sourceConstraint {constraint}\n{INPUT}") +
            "_:s2 sh:sparql _:c SHAPES
             _:c sh:select 'SELECT SHAPES"
    };
    let (own, copy) = (about("_:c"), about("_:copy"));
    assert!(is_same(ResultKind::Report, &own, &copy).await);
}

#[tokio::test]
async fn new_facts_are_exactly_these() {
    let kind = ResultKind::Facts;
    let expected = ":a :p _:x\n_:x :p :b";
    assert!(is_same(kind, expected, ":a :p _:y\n_:y :p :b").await);
    for wrong in [
        "",
        ":a :p _:x",
        ":a :p _:x\n_:x :p :b\n:a :p :b",
        ":a :p _:x\n_:x :p :b\n:a :p :b :graph",
    ] {
        assert!(!is_same(kind, expected, wrong).await, "{wrong}");
    }
    let known = "\n_:n :name 'one DATA\n_:m :name 'two DATA";
    let expected = format!(":a :p _:n{known}");
    assert!(is_same(kind, &expected, &expected).await);
    assert!(!is_same(kind, &expected, &format!(":a :p _:m{known}")).await);
    unchecked(compare(kind, &expected, ":a :p _:n").await);
}

#[tokio::test]
async fn nodes_count_with_or_without_their_order() {
    let list = |nodes: &str| {
        nodes
            .split_whitespace()
            .enumerate()
            .fold(String::new(), |all, (at, node)| {
                all + &format!("_:l rdf:_{} {node}\n", at + 1)
            })
    };
    for (expected, given, in_order, any_order) in [
        (":a :b", ":a :b", true, true),
        (":a :b", ":b :a", false, true),
        (":a :a :b", ":a :b", false, false),
        (":a :a :b", ":a :b :b", false, false),
        (":a", "", false, false),
        ("", "", true, true),
        ("_:x _:x _:y", "_:p _:p _:q", true, true),
        ("_:x _:x _:y", "_:p _:q _:q", false, true),
        ("_:x _:x _:y", "_:p _:q _:r", false, false),
        ("'a", ":a", false, false),
    ] {
        for (ordered, right) in [(true, in_order), (false, any_order)] {
            let kind = ResultKind::Nodes { ordered, by_value: false };
            let same = is_same(kind, &list(expected), &list(given)).await;
            assert_eq!(same, right, "{expected} / {given} / {ordered}");
        }
    }
    // More than nine nodes: the places are numbers and not texts.
    let many = list(&"'x ".repeat(12)) + "_:l rdf:_13 'y";
    assert!(
        is_same(
            ResultKind::Nodes { ordered: true, by_value: false },
            &many,
            &many
        )
        .await
    );
}

#[tokio::test]
async fn nodes_must_have_the_form_of_a_list() {
    for given in [
        "_:l rdf:_2 :a",
        "_:l rdf:_0 :a",
        "_:l rdf:_01 :a",
        "_:l rdf:_1 :a\n_:l rdf:_1 :b",
        "_:l rdf:_1 :a\n_:m rdf:_2 :b",
        "_:l rdf:_1 :a\n_:l type rdf:Seq",
        "_:l :p :a",
        "_:l rdf:_1 :a :graph",
        "_:l rdf:_99999999999999999999999999 :a",
    ] {
        let kind = ResultKind::Nodes { ordered: true, by_value: false };
        let result = compare(kind, "_:l rdf:_1 :a", given).await;
        assert_eq!(result, Err(ResultError::Nodes), "{given}");
    }
}
