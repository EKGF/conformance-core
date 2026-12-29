//! Tests of the outcomes in a report.

use crate::{
    index::CheckKind,
    judge::{Answer, ErratumAnswer, Failure, Grade},
    product::ProductIdentity,
    runner::{CheckResult, Record, SelectionResult},
};

/// The end of the report for one result: the outcome and the notes.
fn outcome(result: CheckResult, known: Option<&str>) -> String {
    let record = Record {
        check: "a/b".parse().unwrap(),
        kind: CheckKind::Entails,
        case_name: "A".parse().unwrap(),
        case_iri: None,
        result,
        unchecked: None,
        other_spelling: false,
        by_value: None,
        versions: Vec::new(),
        known: known.map(|reason| reason.parse().unwrap()),
        errata: Vec::new(),
    };
    let result = SelectionResult {
        suite:     "example".parse().unwrap(),
        profile:   "owl2-el".parse().unwrap(),
        semantics: None,
        selected:  1,
        records:   vec![record],
    };
    let product = ProductIdentity {
        name:    "x".to_owned(),
        version: "1".to_owned(),
        iri:     None,
    };
    let report = result.to_earl(&product);
    report
        .split_once("earl:outcome earl:")
        .unwrap()
        .1
        .to_owned()
}

fn graded(grade: Grade, answer: Answer) -> CheckResult {
    CheckResult::Graded { grade, answer, detail: None }
}

#[test]
fn every_result_has_its_outcome() {
    let passed = outcome(graded(Grade::Passed, Answer::Proved), None);
    assert_eq!(passed, "passed ] .\n");
    let nothing = graded(Grade::PassedNothingFound, Answer::NotDerived);
    let nothing = outcome(nothing, None);
    assert!(nothing.starts_with("passed ;"), "{nothing}");
    assert!(nothing.contains("nothing found"), "{nothing}");
    let failed = graded(
        Grade::Failed(Failure::Crash),
        Answer::Crash("boom".to_owned()),
    );
    let failed = outcome(failed, Some("It is \"old\"."));
    assert!(failed.starts_with("failed ;"), "{failed}");
    assert!(
        failed.contains(r#"known failure: It is \"old\"."#),
        "{failed}"
    );
    let unsupported = graded(
        Grade::Unsupported,
        Answer::Unsupported("no rules".to_owned()),
    );
    let unsupported = outcome(unsupported, None);
    assert!(
        unsupported.starts_with("inapplicable ;"),
        "{unsupported}"
    );
    assert!(unsupported.contains("no rules"), "{unsupported}");
    let erratum = graded(
        Grade::Erratum(ErratumAnswer::Other),
        Answer::Proved,
    );
    assert!(outcome(erratum, None).starts_with("cantTell ;"));
    let damaged = outcome(CheckResult::NotJudged("no file".to_owned()), None);
    assert!(damaged.starts_with("cantTell ;"), "{damaged}");
    assert!(damaged.contains("no file"), "{damaged}");
}
