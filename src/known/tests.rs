//! Tests of the list of known failures.

use {
    super::*,
    crate::judge::{ErratumAnswer, Failure, Grade},
};

const ENTRY: &str = "[[failure]]\ncheck = \"a/b\"\nresult = \
                     \"nothing-found\"\nreason = \"why\"\n";

#[test]
fn a_list_is_read() {
    let text = format!("{ENTRY}link = \"https://example.org/1\"\n");
    let known = KnownFailures::from_toml(&text).unwrap();
    let entry = known.get(&"a/b".parse().unwrap()).unwrap();
    assert_eq!(entry.result, Failure::NothingFound);
    assert!(entry.link.is_some());
    assert_eq!(
        KnownFailures::from_toml("").unwrap(),
        KnownFailures::default()
    );
}

#[test]
fn a_wrong_list_is_refused() {
    let invalid = |text: String| {
        matches!(
            KnownFailures::from_toml(&text),
            Err(KnownFailuresError::Invalid(_))
        )
    };
    assert!(invalid(
        ENTRY.replace("nothing-found", "sometimes")
    ));
    assert!(invalid(ENTRY.replace("reason", "why")));
    assert!(invalid(ENTRY.replace("a/b", "a")));
    assert!(invalid(
        ENTRY.replace("[[failure]]", "[[failures]]")
    ));
    assert!(invalid(format!("{ENTRY}note = 1\n")));
    let twice = KnownFailures::from_toml(&format!("{ENTRY}{ENTRY}"));
    assert!(matches!(twice, Err(KnownFailuresError::Twice(_))));
    let no_reason = KnownFailures::from_toml(&ENTRY.replace("why", " "));
    assert!(matches!(
        no_reason,
        Err(KnownFailuresError::NoReason(_))
    ));
}

#[test]
fn every_failure_has_the_same_name_in_the_file_and_in_messages() {
    for failure in [
        Failure::WrongAnswer,
        Failure::NothingFound,
        Failure::AnswerToAnotherQuestion,
        Failure::ErrorSyntax,
        Failure::ErrorLimit,
        Failure::ErrorInternal,
        Failure::ErrorProtocol,
        Failure::Crash,
        Failure::TimeLimit,
    ] {
        let known = KnownFailures::from_toml(
            &ENTRY.replace("nothing-found", &failure.to_string()),
        );
        assert_eq!(
            known.unwrap().iter().next().unwrap().result,
            failure
        );
    }
}

#[test]
fn a_check_that_is_not_in_the_list_must_not_fail() {
    assert_eq!(Verdict::of(Grade::Passed, None), Verdict::Good);
    assert_eq!(
        Verdict::of(Grade::PassedNothingFound, None),
        Verdict::Good
    );
    assert!(matches!(
        Verdict::of(Grade::Unsupported, None),
        Verdict::Noted(_)
    ));
    let erratum = Grade::Erratum(ErratumAnswer::Other);
    assert!(matches!(
        Verdict::of(erratum, None),
        Verdict::Noted(_)
    ));
    assert!(matches!(
        Verdict::of(Grade::Failed(Failure::Crash), None),
        Verdict::Bad(_)
    ));
}

#[test]
fn a_check_in_the_list_must_fail_in_the_same_way() {
    let known = KnownFailures::from_toml(ENTRY).unwrap();
    let entry = known.iter().next();
    let verdict = |grade| Verdict::of(grade, entry);
    assert!(matches!(
        verdict(Grade::Failed(Failure::NothingFound)),
        Verdict::Noted(_)
    ));
    for grade in [
        Grade::Failed(Failure::WrongAnswer),
        Grade::Failed(Failure::Crash),
        Grade::Passed,
        Grade::PassedNothingFound,
        Grade::Unsupported,
    ] {
        assert!(
            matches!(verdict(grade), Verdict::Bad(_)),
            "{grade}"
        );
    }
}
