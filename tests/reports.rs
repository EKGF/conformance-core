//! Tests of the reports of a run.

mod products;

use {
    conformance_core::{
        profile::Profile,
        runner::{Runner, RunnerError},
    },
    products::{
        Nothing,
        Table,
        Trouble,
        Troubled,
        arguments,
        consistency,
        example,
        known,
        selections,
    },
    std::{fs, path::PathBuf},
};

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
        let mut files: Vec<(PathBuf, String)> =
            fs::read_dir(folder.path().join("out"))
                .into_iter()
                .flatten()
                .map(|entry| entry.unwrap().path())
                .map(|path| (path.clone(), fs::read_to_string(path).unwrap()))
                .collect();
        files.sort();
        files
    };
    assert_eq!(report(&["chain-1"]).await.len(), 0);
    assert_eq!(report(&["--list"]).await.len(), 0);
    let first = report(&[]).await;
    assert_eq!(first.len(), 3);
    assert_eq!(first, report(&[]).await);
    let logic = first
        .iter()
        .find(|(path, _)| path.to_str().unwrap().contains("owl2-rl"))
        .unwrap();
    let version = concat!(
        "doap:revision \"",
        env!("CARGO_PKG_VERSION"),
        "\" ."
    );
    let written = logic.1.replace(version, "doap:revision \"VERSION\" .");
    let expected = "tests/expected/table-owl2-rl.ttl";
    if std::env::var_os("UPDATE_EXPECTED").is_some() {
        fs::write(expected, &written).unwrap();
    }
    let mut expected = fs::read_to_string(expected).unwrap();
    // Only a profile in the list has an address.
    if let Ok(profile) = Profile::from_token("owl2-rl") {
        let address = format!("conf:profile <{}>", profile.iri());
        expected = expected.replace(
            "conf:profile [ dct:identifier \"owl2-rl\" ]",
            &address,
        );
    }
    assert_eq!(written, expected);
}

#[tokio::test]
async fn a_report_needs_the_name_of_the_product() {
    let folder = tempfile::tempdir().unwrap();
    let runner =
        Runner::new(Troubled(Trouble::OtherAnswer)).select(consistency().await);
    let result = runner.reports(folder.path()).run(&arguments(&[])).await;
    assert!(matches!(result, Err(RunnerError::NoIdentity)));
}

#[tokio::test]
async fn a_report_of_failures_says_how_they_failed() {
    let selection = consistency().await.known_failures(known(&[(
        "clash-1/inconsistent",
        "nothing-found",
    )]));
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
        assert!(
            report.contains(text),
            "{text} is not in\n{report}"
        );
    }
}
