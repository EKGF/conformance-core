//! Tests of the runner with the example products.

mod products;

use {
    conformance_core::{
        index::CheckKind,
        judge::{ErratumAnswer, Failure, Grade, ProductErrorKind},
        product::Product,
        rdf::ComparisonLimit,
        runner::{CheckResult, RunOutcome, Runner, RunnerError, Selection},
        suite::Suite,
    },
    products::{
        Nothing,
        Table,
        Trouble,
        Troubled,
        arguments,
        consistency,
        copy_example,
        example,
        known,
        selections,
    },
    sha2::Digest as _,
    std::{
        fmt::Write as _,
        fs,
        time::{Duration, Instant},
    },
};

async fn run<P: Product>(product: P, more: &[&str]) -> RunOutcome {
    let suite = example().await;
    let runner = selections(&suite)
        .into_iter()
        .fold(Runner::new(product), Runner::select);
    runner.run(&arguments(more)).await.unwrap()
}

fn grades(outcome: &RunOutcome) -> Vec<(String, Option<Grade>)> {
    let records = outcome.results().iter().flat_map(|result| &result.records);
    records
        .map(|record| (record.check.to_string(), record.result.grade()))
        .collect()
}

#[tokio::test]
async fn the_table_passes_everything() {
    let outcome = run(Table, &[]).await;
    assert!(!outcome.has_failed());
    let grades = grades(&outcome);
    assert_eq!(grades.len(), 15);
    for (check, grade) in grades {
        let expected = match check.as_str() {
            "erratum-1/entails" => Grade::Erratum(ErratumAnswer::AsCorrected),
            "something-1/not-entails" => Grade::PassedNothingFound,
            _ => Grade::Passed,
        };
        assert_eq!(grade, Some(expected), "{check}");
    }
}

#[tokio::test]
async fn a_product_that_knows_nothing_is_seen_for_what_it_is() {
    let outcome = run(Nothing, &[]).await;
    assert!(outcome.has_failed());
    let grades = grades(&outcome);
    let count = |wanted| {
        grades
            .iter()
            .filter(|(_, grade)| *grade == Some(wanted))
            .count()
    };
    assert_eq!(count(Grade::Passed), 0);
    assert_eq!(count(Grade::PassedNothingFound), 3);
    assert_eq!(count(Grade::Failed(Failure::NothingFound)), 4);
    assert_eq!(count(Grade::Failed(Failure::WrongAnswer)), 2);
    assert_eq!(count(Grade::Unsupported), 5);
    let summary = outcome.summary();
    let row = |kind: &str| {
        let line = summary
            .lines()
            .find(|line| line.starts_with(&format!("{kind} ")))
            .unwrap();
        line.split_whitespace()
            .skip(1)
            .map(|n| n.parse().unwrap())
            .collect::<Vec<usize>>()
    };
    assert_eq!(row("consistent"), [1, 0, 1, 0, 0, 0, 0, 0, 0]);
    assert_eq!(row("inconsistent"), [1, 0, 0, 1, 0, 0, 0, 0, 0]);
    assert_eq!(row("closure"), [1, 0, 0, 0, 0, 1, 0, 0, 0]);
    assert!(
        !summary.to_lowercase().contains("total") && !summary.contains('%')
    );
}

#[tokio::test]
async fn every_way_of_failing_is_a_result_of_its_own() {
    for (trouble, failure) in [
        (Trouble::Panic, Failure::Crash),
        (Trouble::Wait, Failure::TimeLimit),
        (Trouble::Loop, Failure::TimeLimit),
        (
            Trouble::Error(ProductErrorKind::Syntax),
            Failure::ErrorSyntax,
        ),
        (
            Trouble::Error(ProductErrorKind::Limit),
            Failure::ErrorLimit,
        ),
        (
            Trouble::Error(ProductErrorKind::Internal),
            Failure::ErrorInternal,
        ),
        (
            Trouble::OtherAnswer,
            Failure::AnswerToAnotherQuestion,
        ),
    ] {
        let runner = Runner::new(Troubled(trouble.clone()))
            .time_limit(Duration::from_millis(100))
            .select(consistency().await);
        let started = Instant::now();
        let outcome = runner.run(&arguments(&[])).await.unwrap();
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "{trouble:?} was not stopped"
        );
        assert!(outcome.has_failed());
        let grades = grades(&outcome);
        assert_eq!(grades.len(), 2, "{trouble:?} ended the run");
        for (check, grade) in grades {
            assert_eq!(
                grade,
                Some(Grade::Failed(failure)),
                "{trouble:?} {check}"
            );
        }
    }
}

#[tokio::test]
async fn the_message_of_a_panic_is_kept() {
    let runner =
        Runner::new(Troubled(Trouble::Panic)).select(consistency().await);
    let outcome = runner.run(&arguments(&[])).await.unwrap();
    let CheckResult::Graded { answer, .. } =
        &outcome.results()[0].records[0].result
    else {
        panic!()
    };
    assert_eq!(answer.to_string(), "crash: panic: on purpose");
}

#[tokio::test]
async fn wrong_facts_name_what_is_missing_and_what_is_extra() {
    let [logic, ..] = selections(&example().await);
    let runner = Runner::new(Troubled(Trouble::Facts(WRONG.to_owned())))
        .select(logic.kinds([CheckKind::Closure]));
    let outcome = runner.run(&arguments(&[])).await.unwrap();
    let CheckResult::Graded { answer, .. } =
        &outcome.results()[0].records[0].result
    else {
        panic!()
    };
    let text = answer.to_string();
    assert!(
        text.contains("3 facts missing") && text.contains("1 facts extra"),
        "{text}"
    );
}

#[tokio::test]
async fn known_failures_must_fail_as_the_list_says() {
    for (entries, fails) in [
        (
            known(&[("clash-1/inconsistent", "nothing-found")]),
            false,
        ),
        (known(&[("clash-1/inconsistent", "crash")]), true),
        (known(&[]), true),
        // This one passes, so it may not be in the list.
        (
            known(&[
                ("clash-1/inconsistent", "nothing-found"),
                ("chain-1/consistent", "nothing-found"),
            ]),
            true,
        ),
    ] {
        let selection = consistency().await.known_failures(entries.clone());
        let outcome = Runner::new(Nothing)
            .select(selection)
            .run(&arguments(&[]))
            .await
            .unwrap();
        assert_eq!(outcome.has_failed(), fails, "{entries:?}");
    }
}

#[tokio::test]
async fn a_run_that_makes_no_sense_does_not_start() {
    let error = async |selections: Vec<Selection>| {
        let runner = selections
            .into_iter()
            .fold(Runner::new(Nothing), Runner::select);
        runner.run(&arguments(&["--list"])).await.unwrap_err()
    };
    let suite = example().await;
    let [logic, ..] = selections(&suite);
    let with = |check, result| {
        vec![logic.clone().known_failures(known(&[(check, result)]))]
    };
    assert!(matches!(
        error(vec![]).await,
        RunnerError::NoSelection
    ));
    assert!(matches!(
        error(with("no-1/entails", "crash")).await,
        RunnerError::UnknownCheck(_)
    ));
    assert!(matches!(
        error(with("syntax-1/read", "crash")).await,
        RunnerError::NotSelected { .. }
    ));
    let erratum = error(with("erratum-1/entails", "wrong-answer")).await;
    assert!(matches!(erratum, RunnerError::KnownErratum(_)));
    let twice = error(vec![logic.clone(), logic.clone()]).await;
    assert!(matches!(twice, RunnerError::SelectionTwice(_)));
    let empty = error(vec![Selection::new(
        &suite,
        "owl2-rk".parse().unwrap(),
    )])
    .await;
    assert!(matches!(empty, RunnerError::EmptySelection(_)));
}

#[tokio::test]
async fn the_semantics_choose_the_checks() {
    let suite = example().await;
    let count = async |semantics: &str| {
        let selection = Selection::new(&suite, "owl2-rl".parse().unwrap())
            .semantics(semantics.parse().unwrap());
        Runner::new(Table)
            .select(selection)
            .run(&arguments(&["--list"]))
            .await
            .unwrap()
            .results()[0]
            .selected
    };
    assert_eq!(count("owl2-rdf-based-semantics").await, 9);
    assert_eq!(count("owl2-direct-semantics").await, 7);
}

#[tokio::test]
async fn listing_opens_no_document() {
    let folder = copy_example();
    fs::remove_dir_all(folder.path().join("cases")).unwrap();
    let suite = Suite::open_folder(folder.path()).await.unwrap();
    let [logic, ..] = selections(&suite);
    let outcome = Runner::new(Table)
        .select(logic)
        .run(&arguments(&["--list"]))
        .await
        .unwrap();
    assert_eq!(outcome.results()[0].records, []
        as [conformance_core::runner::Record; 0]);
}

#[tokio::test]
async fn a_damaged_suite_is_not_the_fault_of_the_product() {
    let folder = copy_example();
    fs::write(
        folder.path().join("cases/chain-1/conclusion.nt"),
        "",
    )
    .unwrap();
    let suite = Suite::open_folder(folder.path()).await.unwrap();
    let [logic, ..] = selections(&suite);
    let runner = Runner::new(Table).select(logic.kinds([CheckKind::Entails]));
    let outcome = runner.run(&arguments(&[])).await.unwrap();
    assert!(outcome.has_failed());
    let record = &outcome.results()[0].records[0];
    assert_eq!(record.check.as_str(), "chain-1/entails");
    assert!(
        matches!(&record.result, CheckResult::NotJudged(why) if why.contains("checksum"))
    );
}

#[tokio::test]
async fn a_damaged_document_is_found_before_the_product_gets_it() {
    let folder = copy_example();
    fs::write(folder.path().join("cases/clash-1/premise.nt"), "").unwrap();
    let suite = Suite::open_folder(folder.path()).await.unwrap();
    let [logic, ..] = selections(&suite);
    let runner =
        Runner::new(Table).select(logic.kinds([CheckKind::Inconsistent]));
    let outcome = runner.run(&arguments(&[])).await.unwrap();
    assert!(matches!(
        outcome.results()[0].records[0].result,
        CheckResult::NotJudged(_)
    ));
}

/// A ring in which each node also goes to the one that is `jump` places on. All
/// nodes look alike, so only trying one after the other shows whether two such
/// networks are the same.
fn network(label: &str, jump: usize) -> String {
    const SIZE: usize = 6000;
    let mut text = String::new();
    for from in 0..SIZE {
        for by in [1, jump] {
            let to = (from + by) % SIZE;
            writeln!(text, "_:{label}{from} <urn:p> _:{label}{to} .").unwrap();
        }
    }
    text
}

/// One answer never stops the run, however much work it is to judge.
#[tokio::test]
async fn judging_has_a_time_limit_too() {
    let folder = copy_example();
    let expected = network("a", 77);
    fs::write(
        folder.path().join("cases/closure-1/result.nq"),
        &expected,
    )
    .unwrap();
    let index = folder.path().join("index.json");
    let text = fs::read_to_string(&index).unwrap();
    let old =
        "abbddee6d01875fa0b0ee410ef35b3e035d48c571c7a2b578ad6b35066b513fe";
    let new = sha2::Sha256::digest(&expected);
    let new = new.iter().fold(String::new(), |mut all, byte| {
        write!(all, "{byte:02x}").unwrap();
        all
    });
    assert!(text.contains(old));
    fs::write(&index, text.replace(old, &new)).unwrap();
    let suite = Suite::open_folder(folder.path()).await.unwrap();
    let [logic, ..] = selections(&suite);
    let runner = Runner::new(Troubled(Trouble::Facts(network("b", 100))))
        .time_limit(Duration::from_secs(1))
        .comparison_limit(ComparisonLimit {
            steps: u64::MAX,
            ..ComparisonLimit::default()
        })
        .select(logic.kinds([CheckKind::Closure]));
    let started = Instant::now();
    let outcome = runner.run(&arguments(&[])).await.unwrap();
    assert!(started.elapsed() < Duration::from_secs(20));
    assert_eq!(grades(&outcome)[0].1, Some(TOO_LONG));
}

const WRONG: &str = "<urn:a> <urn:b> <urn:c> .\n";

const TOO_LONG: Grade = Grade::Failed(Failure::ErrorLimit);

/// A plug-in may forget to look at the errors of the sink. Then what came
/// before the error is not the whole answer.
#[tokio::test]
async fn an_error_that_the_product_ignores_still_counts() {
    let right =
        fs::read_to_string("tests/suites/example/cases/closure-1/result.nq")
            .unwrap();
    let [logic, ..] = selections(&example().await);
    let closure = logic.kinds([CheckKind::Closure]);
    for (more, expected) in [
        ("", Grade::Passed),
        (
            "<urn:a> <urn:b>\n",
            Grade::Failed(Failure::ErrorInternal),
        ),
    ] {
        let facts = Trouble::Facts(right.clone() + more);
        let runner = Runner::new(Troubled(facts)).select(closure.clone());
        let outcome = runner.run(&arguments(&[])).await.unwrap();
        assert_eq!(grades(&outcome)[0].1, Some(expected), "{more}");
    }
}
