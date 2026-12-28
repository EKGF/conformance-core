//! Tests of the runner with the example products.

mod products;

use conformance_core::Arguments;
use conformance_core::index::CheckKind;
use conformance_core::judge::{ErratumAnswer, Failure, Grade, ProductErrorKind};
use conformance_core::known::KnownFailures;
use conformance_core::product::Product;
use conformance_core::profile::Profile;
use conformance_core::runner::{CheckResult, RunOutcome, Runner, RunnerError, Selection};
use conformance_core::suite::Suite;
use products::{Nothing, Table, Trouble, Troubled, example, selections};
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

fn arguments(more: &[&str]) -> Arguments {
    Arguments::from_iter(["test", "--test-threads=2"].iter().chain(more))
}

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

fn known(entries: &[(&str, &str)]) -> KnownFailures {
    let text: String = entries
        .iter()
        .map(|(check, result)| {
            format!("[[failure]]\ncheck = \"{check}\"\nresult = \"{result}\"\nreason = \"r\"\n")
        })
        .collect();
    KnownFailures::from_toml(&text).unwrap()
}

/// Only the consistency checks of the example suite: one of each kind.
async fn consistency() -> Selection {
    let [logic, ..] = selections(&example().await);
    logic.kinds([CheckKind::Consistent, CheckKind::Inconsistent])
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
    assert!(!summary.to_lowercase().contains("total") && !summary.contains('%'));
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
        (Trouble::Error(ProductErrorKind::Limit), Failure::ErrorLimit),
        (
            Trouble::Error(ProductErrorKind::Internal),
            Failure::ErrorInternal,
        ),
        (Trouble::OtherAnswer, Failure::AnswerToAnotherQuestion),
    ] {
        let runner = Runner::new(Troubled(trouble))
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
            assert_eq!(grade, Some(Grade::Failed(failure)), "{trouble:?} {check}");
        }
    }
}

#[tokio::test]
async fn the_message_of_a_panic_is_kept() {
    let runner = Runner::new(Troubled(Trouble::Panic)).select(consistency().await);
    let outcome = runner.run(&arguments(&[])).await.unwrap();
    let CheckResult::Graded { answer, .. } = &outcome.results()[0].records[0].result else {
        panic!()
    };
    assert_eq!(answer.to_string(), "crash: panic: on purpose");
}

#[tokio::test]
async fn wrong_facts_name_what_is_missing_and_what_is_extra() {
    let [logic, ..] = selections(&example().await);
    let runner =
        Runner::new(Troubled(Trouble::WrongFacts)).select(logic.kinds([CheckKind::Closure]));
    let outcome = runner.run(&arguments(&[])).await.unwrap();
    let CheckResult::Graded { answer, .. } = &outcome.results()[0].records[0].result else {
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
        (known(&[("clash-1/inconsistent", "nothing-found")]), false),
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
    let with = |check, result| vec![logic.clone().known_failures(known(&[(check, result)]))];
    assert!(matches!(error(vec![]).await, RunnerError::NoSelection));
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
    let empty = error(vec![Selection::new(&suite, "owl2-rk".parse().unwrap())]).await;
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

/// A copy of the example suite, to damage.
fn copy_example() -> tempfile::TempDir {
    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap().map(Result::unwrap) {
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy(&entry.path(), &target);
            } else {
                fs::copy(entry.path(), target).unwrap();
            }
        }
    }
    let folder = tempfile::tempdir().unwrap();
    copy(Path::new("tests/suites/example"), folder.path());
    folder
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
    assert!(outcome.results()[0].records.is_empty());
}

#[tokio::test]
async fn a_damaged_suite_is_not_the_fault_of_the_product() {
    let folder = copy_example();
    fs::write(folder.path().join("cases/chain-1/conclusion.nt"), "").unwrap();
    let suite = Suite::open_folder(folder.path()).await.unwrap();
    let [logic, ..] = selections(&suite);
    let runner = Runner::new(Table).select(logic.kinds([CheckKind::Entails]));
    let outcome = runner.run(&arguments(&[])).await.unwrap();
    assert!(outcome.has_failed());
    let record = &outcome.results()[0].records[0];
    assert_eq!(record.check.as_str(), "chain-1/entails");
    assert!(matches!(&record.result, CheckResult::NotJudged(why) if why.contains("checksum")));
}

#[tokio::test]
async fn a_damaged_document_is_found_before_the_product_gets_it() {
    let folder = copy_example();
    fs::write(folder.path().join("cases/clash-1/premise.nt"), "").unwrap();
    let suite = Suite::open_folder(folder.path()).await.unwrap();
    let [logic, ..] = selections(&suite);
    let runner = Runner::new(Table).select(logic.kinds([CheckKind::Inconsistent]));
    let outcome = runner.run(&arguments(&[])).await.unwrap();
    assert!(matches!(
        outcome.results()[0].records[0].result,
        CheckResult::NotJudged(_)
    ));
}

#[tokio::test]
async fn reports_are_written_only_for_complete_runs_and_are_always_the_same() {
    let folder = tempfile::tempdir().unwrap();
    let suite = example().await;
    let report = async |more: &[&str]| {
        let runner = selections(&suite)
            .into_iter()
            .fold(Runner::new(Table), Runner::select);
        runner
            .reports(folder.path().join("out"))
            .run(&arguments(more))
            .await
            .unwrap();
        let mut files: Vec<_> = fs::read_dir(folder.path().join("out"))
            .into_iter()
            .flatten()
            .map(|entry| entry.unwrap().path())
            .map(|path| (path.clone(), fs::read_to_string(path).unwrap()))
            .collect();
        files.sort();
        files
    };
    assert!(report(&["chain-1"]).await.is_empty());
    assert!(report(&["--list"]).await.is_empty());
    let first = report(&[]).await;
    assert_eq!(first.len(), 3);
    assert_eq!(first, report(&[]).await);
    let logic = first
        .iter()
        .find(|(path, _)| path.to_str().unwrap().contains("owl2-rl"))
        .unwrap();
    let version = concat!("doap:revision \"", env!("CARGO_PKG_VERSION"), "\" .");
    let written = logic.1.replace(version, "doap:revision \"VERSION\" .");
    let expected = "tests/expected/table-owl2-rl.ttl";
    if std::env::var_os("UPDATE_EXPECTED").is_some() {
        fs::write(expected, &written).unwrap();
    }
    let mut expected = fs::read_to_string(expected).unwrap();
    // This profile is a draft, and only with the feature `drafts` its address is known.
    if let Ok(profile) = Profile::from_token("owl2-rl") {
        let address = format!("conf:profile <{}>", profile.iri());
        expected = expected.replace("conf:profile [ dct:identifier \"owl2-rl\" ]", &address);
    }
    assert_eq!(written, expected);
}

#[tokio::test]
async fn a_report_needs_the_name_of_the_product() {
    let folder = tempfile::tempdir().unwrap();
    let runner = Runner::new(Troubled(Trouble::OtherAnswer)).select(consistency().await);
    let result = runner.reports(folder.path()).run(&arguments(&[])).await;
    assert!(matches!(result, Err(RunnerError::NoIdentity)));
}

#[tokio::test]
async fn a_report_of_failures_says_how_they_failed() {
    let selection = consistency()
        .await
        .known_failures(known(&[("clash-1/inconsistent", "nothing-found")]));
    let outcome = Runner::new(Nothing)
        .select(selection)
        .run(&arguments(&[]))
        .await
        .unwrap();
    let report = outcome.results()[0].to_earl(outcome.identity().unwrap());
    for text in [
        "earl:outcome earl:failed",
        "\"failed: nothing-found\"@en",
        "\"known failure: r\"@en",
        "\"passed, nothing found\"@en",
    ] {
        assert!(report.contains(text), "{text} is not in\n{report}");
    }
}
