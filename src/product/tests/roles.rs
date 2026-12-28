//! A product never gets what a check expects.

use {
    super::*,
    crate::index::{CheckKind, Conversion},
};

const QUADS: &str = "application/n-quads";

/// The role in the case counts, not what the index says about where a document
/// comes from: here each expected result claims to be the document that the
/// check asks about, only in another syntax.
#[tokio::test]
async fn an_expected_result_is_never_in_a_question_of_any_kind() {
    let example = Suite::open_folder("tests/suites/example").await.unwrap();
    let mut kinds: Vec<CheckKind> = Vec::new();
    for case in &example.index().cases {
        for check in &case.checks {
            let id = check.id.as_str();
            let mut hidden: Vec<DocumentName> = Vec::new();
            let (_folder, suite) = changed(case.id.as_str(), |case| {
                for check in &case.checks {
                    let expected = check.question.expected().into_iter();
                    hidden.extend(expected.map(|(name, _)| name.clone()));
                    if let CheckQuestion::Closure { goal, .. } = &check.question
                    {
                        hidden.push(goal.normative.clone());
                    }
                }
                let checks = case.checks.iter();
                let asked = checks
                    .filter(|check| check.id.as_str() == id)
                    .flat_map(|check| check.question.documents())
                    .find(|name| !hidden.contains(name))
                    .unwrap()
                    .clone();
                // So that only the wrong version is in a syntax that the
                // product reads.
                for document in &mut case.documents {
                    if hidden.contains(&document.name) {
                        document.derived_from = Some(Conversion {
                            document: asked.clone(),
                            part:     None,
                            tool:     "x".to_owned(),
                            version:  "1".to_owned(),
                        });
                        // A result in CSV has no other syntax.
                        if document.media_type.as_str() != "text/csv" {
                            document.media_type = QUADS.parse().unwrap();
                        }
                    } else {
                        document.derived_from = None;
                    }
                }
            })
            .await;
            let limit = ComparisonLimit::default();
            let blind = prepared_from(&suite, id, &[QUADS], limit).await;
            assert!(matches!(blind, Prepared::Unreadable(_)), "{id}");
            let all = [
                QUADS,
                TRIPLES,
                "text/turtle",
                "application/sparql-query",
                "application/sparql-update",
            ];
            let prepared = prepared_from(&suite, id, &all, limit).await;
            let Prepared::Ask(question, _) = prepared else {
                panic!("{id} has no question")
            };
            let imports = question.imports.iter().map(|i| &i.input);
            for input in question.inputs().into_iter().chain(imports) {
                let name = &input.document().name;
                assert!(!hidden.contains(name), "{id} hands out {name}");
            }
            kinds.push(check.kind());
        }
    }
    for kind in CheckKind::ALL {
        assert!(
            kinds.contains(&kind),
            "no check of the kind {kind}"
        );
    }
}

/// A report that contradicts its check, or is none, is a mistake of the suite
/// and never of the product.
#[tokio::test]
async fn a_wrong_expected_report_is_a_damaged_suite() {
    let why = async |name: &str| {
        let (_folder, suite) = changed("report-1", |case| {
            case.checks
                .retain(|check| check.kind() == CheckKind::Violates);
            let CheckQuestion::Violates { report, .. } =
                &mut case.checks[0].question
            else {
                panic!()
            };
            *report = name.parse().unwrap();
        })
        .await;
        let case = &suite.index().cases[0];
        let profile = "shacl12-core".parse().unwrap();
        let prepared = prepare(
            &suite,
            case,
            &case.checks[0],
            (&profile, None),
            |_| true,
            ComparisonLimit::default(),
        );
        prepared.await.map(drop).map_err(|error| error.to_string())
    };
    assert_eq!(why("report").await, Ok(()));
    let error = why("good-report").await.unwrap_err();
    assert!(
        error.contains("doesn't fit the kind violates"),
        "{error}"
    );
    let error = why("good-data").await.unwrap_err();
    assert!(error.contains("0 nodes of the type"), "{error}");
}
