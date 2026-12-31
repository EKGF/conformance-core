//! Tests of the numbers of results that a selection should have.

mod products;

use {
    conformance_core::{
        index::CheckKind,
        judge::{ErratumAnswer, Grade},
        product::Product,
        runner::{ExpectedResults, RunOutcome, Runner, Selection},
    },
    products::{Nothing, Table, arguments, example, known, selections},
};

type Numbers = Vec<(CheckKind, Grade, usize)>;

const CORRECTED: Grade = Grade::Erratum(ErratumAnswer::AsCorrected);

/// What the table with the right answers gets.
fn right() -> Numbers {
    vec![
        (CheckKind::Consistent, Grade::Passed, 1),
        (CheckKind::Inconsistent, Grade::Passed, 1),
        (CheckKind::Entails, Grade::Passed, 3),
        (CheckKind::Entails, CORRECTED, 1),
        (CheckKind::NotEntails, Grade::Passed, 1),
        (
            CheckKind::NotEntails,
            Grade::PassedNothingFound,
            1,
        ),
        (CheckKind::Closure, Grade::Passed, 1),
    ]
}

async fn logic() -> Selection {
    let [logic, ..] = selections(&example().await);
    logic
}

async fn run(
    product: impl Product,
    selection: Selection,
    more: &[&str],
) -> RunOutcome {
    let runner = Runner::new(product).select(selection);
    runner.run(&arguments(more)).await.unwrap()
}

/// The numbers that are wrong: what is expected and what is found.
fn wrong(outcome: &RunOutcome) -> Vec<(CheckKind, Grade, usize, usize)> {
    let numbers = outcome.unexpected().iter();
    numbers
        .map(|n| (n.kind, n.grade, n.expected, n.found))
        .collect()
}

#[tokio::test]
async fn the_right_numbers_pass() {
    let selection = logic().await.expected_results(right());
    let outcome = run(Table, selection, &[]).await;
    assert!(!outcome.has_failed(), "{}", outcome.summary());
    assert_eq!(outcome.unexpected(), []);
}

#[tokio::test]
async fn too_few_and_too_many_checks_are_errors() {
    for number in [2, 4] {
        let mut numbers = right();
        numbers[2].2 = number;
        let selection = logic().await.expected_results(numbers);
        let outcome = run(Table, selection, &[]).await;
        assert!(outcome.has_failed());
        assert_eq!(wrong(&outcome), [(
            CheckKind::Entails,
            Grade::Passed,
            number,
            3
        )]);
        let line = format!(
            "error: example::owl2-rl::owl2-rdf-based-semantics: 3 checks of \
             the kind entails have the result \"passed\", and not {number}"
        );
        assert!(outcome.summary().ends_with(&(line + "\n")));
    }
}

/// Each of these passes or is only noted without the numbers.
#[tokio::test]
async fn a_result_that_is_not_expected_fails_its_check() {
    for place in 0..right().len() {
        let mut numbers = right();
        let (kind, grade, number) = numbers.remove(place);
        let selection = logic().await.expected_results(numbers);
        let outcome = run(Table, selection, &[]).await;
        assert_eq!(wrong(&outcome), [(kind, grade, 0, number)]);
        // Also when only this kind of check runs, so without the numbers.
        let mut numbers = right();
        numbers.remove(place);
        let selection = logic().await.expected_results(numbers);
        let some = run(Table, selection, &[&format!("::{kind}::")]).await;
        assert!(some.has_failed(), "{kind}, {grade}");
        assert_eq!(some.unexpected(), []);
    }
}

#[tokio::test]
async fn the_product_may_not_say_that_it_does_not_support_something() {
    let [.., reading] = selections(&example().await);
    let checks = async |numbers: Option<Numbers>| {
        let checks = reading.clone();
        let checks = match numbers {
            Some(numbers) => checks.expected_results(numbers),
            None => checks,
        };
        run(products::Silent, checks, &[]).await
    };
    let without = checks(None).await;
    assert!(!without.has_failed());
    let results = &without.results()[0];
    let mut all = Numbers::new();
    for record in &results.records {
        assert_eq!(record.result.grade(), Some(Grade::Unsupported));
        all.push((record.kind, Grade::Unsupported, 1));
    }
    assert!(checks(Some(vec![])).await.has_failed());
    // The same kind and result may be there more than once.
    assert!(!checks(Some(all)).await.has_failed());
}

#[tokio::test]
async fn known_failures_are_not_in_the_numbers() {
    let kinds = [CheckKind::Consistent, CheckKind::Inconsistent];
    let numbers = [(
        CheckKind::Consistent,
        Grade::PassedNothingFound,
        1,
    )];
    let selection = logic().await.kinds(kinds).expected_results(numbers);
    let known = known(&[("clash-1/inconsistent", "nothing-found")]);
    let listed = selection.clone().known_failures(known);
    assert!(!run(Nothing, listed, &[]).await.has_failed());
    assert!(run(Nothing, selection, &[]).await.has_failed());
}

#[tokio::test]
async fn a_failure_stays_one_when_it_is_in_the_numbers() {
    let failure = Grade::Failed(conformance_core::judge::Failure::NothingFound);
    let selection = logic()
        .await
        .kinds([CheckKind::Inconsistent])
        .expected_results([(CheckKind::Inconsistent, failure, 1)]);
    let outcome = run(Nothing, selection, &[]).await;
    assert_eq!(outcome.unexpected(), []);
    assert!(outcome.has_failed());
}

/// There is no table for one check, but the error is there.
#[tokio::test]
async fn a_wrong_number_is_shown_for_a_single_check() {
    let selection = logic()
        .await
        .kinds([CheckKind::Closure])
        .expected_results([(CheckKind::Closure, Grade::Passed, 2)]);
    let outcome = run(Table, selection, &[]).await;
    assert!(outcome.summary().starts_with("error: example::owl2-rl"));
}

#[tokio::test]
async fn a_list_of_the_checks_compares_nothing() {
    let selection = logic().await.expected_results(right());
    let outcome = run(Table, selection, &["--list"]).await;
    assert!(!outcome.has_failed());
}

#[test]
fn a_file_gives_the_same_list() {
    let read = ExpectedResults::from_toml(
        "[[expected]]\nkind = \"entails\"\nresult = \"passed\"\nchecks = \
         3\n[[expected]]\nkind = \"entails\"\nresult = \
         \"erratum-as-corrected\"\nchecks = 1\n",
    );
    assert_eq!(read.unwrap().into_iter().collect::<Numbers>(), [
        (CheckKind::Entails, Grade::Passed, 3),
        (CheckKind::Entails, CORRECTED, 1),
    ]);
}

#[test]
fn a_wrong_file_is_refused() {
    let entry = |result: &str, checks: &str| {
        format!(
            "[[expected]]\nkind = \"entails\"\nresult = \"{result}\"\nchecks \
             = {checks}\n"
        )
    };
    let passed = entry("passed", "1");
    for (text, message) in [
        (String::new(), "missing field `expected`"),
        (entry("passed", "0"), "nonzero"),
        (entry("failed", "1"), "and not failed"),
        (entry("not-decided", "1"), "and not not-decided"),
        (format!("{passed}why = \"x\"\n"), "unknown field"),
        (
            passed.repeat(2),
            "\"passed\" for entails is twice",
        ),
    ] {
        let error = ExpectedResults::from_toml(&text).unwrap_err().to_string();
        assert!(error.contains(message), "{error}");
    }
}
