//! Tests of the kinds whose right answer is a result: a report, facts or
//! nodes.

use {super::*, crate::index::Case};

/// The index as it was before these kinds.
const BEFORE: &str =
    include_str!("../../../tests/data/index-before-results.json");

#[test]
fn a_suite_from_before_these_kinds_is_read_and_written_without_a_change() {
    let index = read(BEFORE).unwrap();
    assert_eq!(index.to_json().unwrap(), BEFORE);
    assert!(schema_accepts(BEFORE));
    let checks = index.cases.iter().flat_map(|case| &case.checks);
    assert!(checks.clone().count() > 10);
    assert!(checks.into_iter().all(|c| c.question.expected().is_empty()));
}

#[test]
fn wrong_fields_of_results_are_refused_by_the_reader_and_by_the_schema() {
    for (what, from, to) in [
        ("no order", "\"ordered\": true,", ""),
        ("no focus", "\"focus\": null,", ""),
        (
            "an order that is no boolean",
            "\"ordered\": true",
            "\"ordered\": 1",
        ),
        (
            "no severities",
            "\"disallowed_severities\": null,",
            "",
        ),
        (
            "a severity that is no IRI",
            "\"disallowed_severities\": null",
            "\"disallowed_severities\": [\"Violation\"]",
        ),
        (
            "a report for a check that expects none",
            "\"kind\": \"violates\"",
            "\"kind\": \"validate-fails\"",
        ),
        (
            "no report",
            "\"kind\": \"validate-fails\"",
            "\"kind\": \"violates\"",
        ),
        (
            "nodes that nobody expects",
            "\"kind\": \"evaluate\"",
            { "\"kind\": \"evaluate-fails\"" },
        ),
        (
            "facts that nobody expects",
            "\"kind\": \"derive\"",
            { "\"kind\": \"derive-fails\"" },
        ),
        (
            "a variable with a question mark",
            "\"name\": \"number\"",
            "\"name\": \"?number\"",
        ),
        (
            "an unknown field of a pointer",
            "\"start\": \"http://example.org/shapes#test\"",
            "\"node\": 1, \"start\": \"http://example.org/shapes#test\"",
        ),
        (
            "a start that is no IRI",
            "\"start\": \"http://example.org/shapes#test\"",
            "\"start\": \"_:b\"",
        ),
    ] {
        let json = changed(from, to);
        assert!(
            matches!(read(&json), Err(IndexError::Invalid(_))),
            "the reader accepts {what}"
        );
        assert!(
            !schema_accepts(&json),
            "the schema accepts {what}"
        );
    }
}

/// The index with a change in the case with results.
fn with(change: impl FnOnce(&mut Case)) -> Result<(), Mistake> {
    let mut index = read(EXAMPLE).unwrap();
    let id = "shapes-1".parse().unwrap();
    let case = index.cases.iter_mut().find(|case| case.id == id).unwrap();
    change(case);
    index.validate()
}

fn question(case: &mut Case, kind: CheckKind) -> &mut CheckQuestion {
    let mut checks = case.checks.iter_mut();
    &mut checks.find(|check| check.kind() == kind).unwrap().question
}

#[test]
fn the_expected_result_must_be_one() {
    assert_eq!(with(|_| ()), Ok(()));
    for (what, name) in [
        ("a report instead of facts", "report"),
        ("nodes instead of facts", "nodes"),
    ] {
        let result = with(|case| {
            let CheckQuestion::Derive { facts, .. } =
                question(case, CheckKind::Derive)
            else {
                unreachable!()
            };
            *facts = name.parse().unwrap();
        });
        assert!(
            matches!(result, Err(Mistake::ExpectedResult { .. })),
            "{what}: {result:?}"
        );
    }
    let in_turtle = with(|case| {
        let mut documents = case.documents.iter_mut();
        let facts = documents.find(|d| d.name.as_str() == "facts").unwrap();
        facts.media_type = "text/turtle".parse().unwrap();
    });
    assert!(matches!(
        in_turtle,
        Err(Mistake::ExpectedResult { .. })
    ));
    let missing =
        with(|case| case.documents.retain(|d| d.name.as_str() != "nodes"));
    assert!(matches!(
        missing,
        Err(Mistake::NoSuchDocument { .. })
    ));
}

#[test]
fn an_expected_result_is_never_asked_about() {
    let result = with(|case| {
        let CheckQuestion::ValidateFails { data, .. } =
            question(case, CheckKind::ValidateFails)
        else {
            unreachable!()
        };
        *data = "report".parse().unwrap();
    });
    assert!(matches!(
        result,
        Err(Mistake::AnswerInQuestion { .. })
    ));
    // Also when it isn't made from another document.
    let result = with(|case| {
        let mut facts = case.documents.clone().into_iter();
        let mut facts = facts.find(|d| d.name.as_str() == "facts").unwrap();
        facts.derived_from = None;
        case.documents.retain(|d| d.name != facts.name);
        let CheckQuestion::Derive { data, .. } =
            question(case, CheckKind::Derive)
        else {
            unreachable!()
        };
        *data = facts.name.clone();
        case.documents.push(facts);
    });
    assert!(matches!(
        result,
        Err(Mistake::AnswerInQuestion { .. })
    ));
}

/// What counts is the role in the case. It doesn't matter which check expects
/// the document, or what it is made from.
#[test]
fn an_expected_result_is_in_no_question_of_the_case_and_no_import() {
    let own = |case: &mut Case| {
        for document in &mut case.documents {
            document.derived_from = None;
        }
    };
    assert_eq!(with(own), Ok(()));
    let asked = |name: &'static str| {
        with(|case| {
            own(case);
            let CheckQuestion::DeriveFails { data, .. } =
                question(case, CheckKind::DeriveFails)
            else {
                unreachable!()
            };
            *data = name.parse().unwrap();
        })
    };
    assert_eq!(asked("shapes"), Ok(()));
    for name in ["report", "report-conforms", "facts", "nodes"] {
        assert!(
            matches!(asked(name), Err(Mistake::AnswerInQuestion { .. })),
            "{name}"
        );
        let imported = with(|case| {
            own(case);
            case.imports.push(crate::index::Import {
                iri:      "urn:import".parse().unwrap(),
                document: Some(name.parse().unwrap()),
                reason:   None,
            });
        });
        assert!(
            matches!(imported, Err(Mistake::ImportOfPart { .. })),
            "{name}"
        );
    }
}

#[test]
fn lists_of_severities_and_variables_are_sorted() {
    let severities = |list: &[&str]| {
        with(|case| {
            let CheckQuestion::Violates { disallowed_severities, .. } =
                question(case, CheckKind::Violates)
            else {
                unreachable!()
            };
            let list = list.iter().map(|iri| iri.parse().unwrap());
            *disallowed_severities = Some(list.collect());
        })
    };
    assert_eq!(severities(&[]), Ok(()));
    assert_eq!(severities(&["urn:a", "urn:b"]), Ok(()));
    for wrong in [["urn:b", "urn:a"], ["urn:a", "urn:a"]] {
        assert!(matches!(
            severities(&wrong),
            Err(Mistake::ListNotSorted(_))
        ));
    }
    let twice = with(|case| {
        let CheckQuestion::Evaluate { evaluation, .. } =
            question(case, CheckKind::Evaluate)
        else {
            unreachable!()
        };
        evaluation.scope.push(evaluation.scope[0].clone());
    });
    assert!(matches!(twice, Err(Mistake::ListNotSorted(_))));
}

/// The example, with a reason to compare the nodes by value.
fn by_value(json: &str) -> String {
    changed(
        "\"nodes\": \"nodes\",",
        &format!("\"by_value\": {json}, \"nodes\": \"nodes\","),
    )
}

#[test]
fn a_check_of_nodes_can_say_why_it_compares_by_value() {
    let json = by_value("\"SPARQL names no spelling\"");
    assert!(schema_accepts(&json));
    let index = read(&json).unwrap();
    let written = index.to_json().unwrap();
    assert_eq!(read(&written).unwrap(), index);
    let reasons = |index: &Index| -> Vec<String> {
        let checks = index.cases.iter().flat_map(|case| &case.checks);
        checks
            .filter_map(|check| {
                match &check.question {
                    CheckQuestion::Evaluate { by_value, .. } => {
                        by_value.clone()
                    },
                    _ => None,
                }
            })
            .collect()
    };
    assert_eq!(reasons(&index), ["SPARQL names no spelling"]);
    // Without it the text counts, and nothing new is in the file.
    let index = read(EXAMPLE).unwrap();
    assert_eq!(reasons(&index), [""; 0]);
    assert!(!index.to_json().unwrap().contains("by_value"));
}

#[test]
fn a_comparison_by_value_needs_a_reason_and_nodes() {
    for json in ["null", "true"] {
        let json = by_value(json);
        assert!(
            matches!(read(&json), Err(IndexError::Invalid(_))),
            "{json}"
        );
        assert!(!schema_accepts(&json));
    }
    for json in ["\"\"", "\" \""] {
        assert!(
            matches!(
                read(&by_value(json)),
                Err(IndexError::Mistake(Mistake::ByValueReason(_)))
            ),
            "{json}"
        );
    }
    let report = changed(
        "\"report\": \"report\",",
        "\"by_value\": \"why\", \"report\": \"report\",",
    );
    assert!(matches!(
        read(&report),
        Err(IndexError::Invalid(_))
    ));
    assert!(!schema_accepts(&report));
}
