//! Tests of the command `conformance`, with the example worker.

use std::{
    fs,
    io::Write as _,
    process::{Command, Output, Stdio},
};

/// The command that starts Python has another name on Windows.
const PYTHON: &str = if cfg!(windows) { "python" } else { "python3" };
const LOGIC: [&str; 4] = [
    "--suite=tests/suites/example",
    "--profile=owl2-rl",
    "--semantics=owl2-rdf-based-semantics",
    "--time-limit=5",
];

const RIGHT: &str = "--expected-results=tests/expected-results/right.toml";
const WRONG: &str = "--expected-results=tests/expected-results/wrong.toml";

fn conformance(action: &str, options: &[&str], worker: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_conformance"));
    command.arg(action).args(options);
    if !worker.is_empty() {
        command.arg("--").args(worker);
    }
    command
}

fn example(action: &str, options: &[&str]) -> Command {
    let options = [LOGIC.as_slice(), options].concat();
    let worker = [PYTHON, "-I", "tests/worker/example_worker.py"];
    conformance(action, &options, &worker)
}

fn text(bytes: &[u8]) -> &str { str::from_utf8(bytes).unwrap() }

/// Asks for these checks and gives the output.
fn ask(command: &mut Command, checks: &str) -> Output {
    let command = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(checks.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn a_run_shows_each_check_and_the_table_and_writes_the_report() {
    let folder = tempfile::tempdir().unwrap();
    let reports = format!("--reports={}", folder.path().display());
    let output = example("run", &[&reports]).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let shown = text(&output.stdout);
    let ran = |line: &str| {
        line.contains("::entails::chain-1/entails ") && line.ends_with("ok")
    };
    assert!(shown.lines().any(ran), "{shown}");
    assert!(shown.contains("nothing found"), "{shown}");
    assert!(shown.contains("example-worker 1.0.0"), "{shown}");
    let names = fs::read_dir(folder.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap());
    assert_eq!(names.collect::<Vec<_>>(), [
        "earl-example-worker-example-owl2-rl-owl2-rdf-based-semantics.ttl"
    ]);
}

#[test]
fn a_run_of_some_checks_writes_no_report() {
    let folder = tempfile::tempdir().unwrap();
    let reports = format!("--reports={}", folder.path().display());
    let output = example("run", &[&reports, "--filter=chain-1/entails"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(text(&output.stdout).contains("1 passed; 0 failed"));
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
}

#[test]
fn a_failed_check_and_a_failed_command_have_other_exit_codes() {
    let known = "--known-failures=tests/known-failures/nothing-logic.toml";
    // The example worker passes these checks, so the list is wrong.
    let output = example("run", &[known]).output().unwrap();
    assert_eq!(output.status.code(), Some(101));
    assert!(text(&output.stdout).contains("Remove it from the list"));
    let output = example("run", &["--suite=nowhere"]).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn what_is_wrong_with_the_arguments_is_named() {
    for (options, message) in [
        (
            ["--suite=nowhere", "--profile=owl2-rl"].as_slice(),
            "nowhere",
        ),
        (
            &["--suite=tests/suites/example", "--profile=owl2-xl"],
            "has no checks",
        ),
        (
            &["--suite=tests/suites/example", "--profile=OWL"],
            "small letters",
        ),
        (
            &["--suite=x", "--profile=x", "--kind=follows"],
            "not-entails",
        ),
        (
            &["--suite=x", "--profile=x", "--time-limit=0"],
            "more than zero",
        ),
    ] {
        let action = if message == "more than zero" {
            "run"
        } else {
            "list"
        };
        let worker: &[&str] = if action == "run" { &[PYTHON] } else { &[] };
        let output = conformance(action, options, worker).output().unwrap();
        assert_eq!(output.status.code(), Some(2));
        let shown = text(&output.stderr);
        assert!(shown.contains(message), "{shown}");
    }
}

#[test]
fn the_list_has_a_line_for_each_check() {
    let options = [&LOGIC[..3], &["--kind=entails", "--kind=closure"]].concat();
    let output = conformance("list", &options, &[]).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let lines: Vec<_> = text(&output.stdout).lines().collect();
    assert_eq!(lines.len(), 5);
    assert_eq!(
        lines[0],
        r#"{"check":"chain-1/entails","kind":"entails","case_name":"chain-1"}"#
    );
}

#[test]
fn checks_are_answered_in_the_order_of_the_questions() {
    let checks =
        "clash-1/inconsistent\nerratum-1/entails\nchain-1/consistent\n";
    let output = ask(&mut example("ask", &[]), checks);
    assert!(output.status.success(), "{output:?}");
    let results = ["passed", "erratum", "nothing-found"];
    let lines: Vec<_> = text(&output.stdout).lines().collect();
    assert_eq!(lines.len(), results.len());
    for ((line, check), result) in lines.iter().zip(checks.lines()).zip(results)
    {
        assert!(
            line.contains(&format!(r#""check":"{check}""#)),
            "{line}"
        );
        assert!(
            line.contains(&format!(r#""result":"{result}""#)),
            "{line}"
        );
        assert!(
            line.contains(r#""product":"example-worker""#),
            "{line}"
        );
    }
}

#[test]
fn a_question_about_another_check_ends_the_command() {
    let output = ask(&mut example("ask", &[]), "profile-1/member\n");
    assert_eq!(output.status.code(), Some(2));
    assert!(text(&output.stderr).contains("profile-1/member is not selected"));
}

/// What `ask` says about these checks.
fn asked(options: &[&str], checks: &str) -> String {
    let output = ask(&mut example("ask", options), checks);
    assert!(output.status.success(), "{output:?}");
    text(&output.stdout).to_owned()
}

fn compare(options: &[&str], results: &str) -> Output {
    let options = [&LOGIC[..3], options].concat();
    ask(
        &mut conformance("compare", &options, &[]),
        results,
    )
}

#[test]
fn numbers_are_compared_when_each_check_has_a_result() {
    let listed = conformance("list", &LOGIC[..3], &[]).output().unwrap();
    let checks: Vec<_> = text(&listed.stdout)
        .lines()
        .map(|line| line.split('"').nth(3).unwrap())
        .collect();
    let results = asked(&[], &(checks.join("\n") + "\n"));
    let output = compare(&[RIGHT], &results);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(text(&output.stdout), "");
    // The same check twice is one check.
    let output = compare(&[RIGHT], &results.repeat(2));
    assert!(output.status.success(), "{output:?}");

    let output = compare(&[WRONG], &results);
    assert_eq!(output.status.code(), Some(101));
    assert_eq!(
        text(&output.stdout),
        "error: example::owl2-rl::owl2-rdf-based-semantics: 3 checks of the \
         kind entails have the result \"passed\", and not 2\n"
    );

    let some = results.lines().take(2).collect::<Vec<_>>().join("\n");
    let output = compare(&[WRONG], &some);
    assert!(output.status.success(), "{output:?}");
    assert!(text(&output.stdout).contains("2 of 9 checks ran"));
}

#[test]
fn a_run_with_a_wrong_number_fails() {
    assert!(example("run", &[RIGHT]).status().unwrap().success());
    let output = example("run", &[WRONG]).output().unwrap();
    assert_eq!(output.status.code(), Some(101));
    assert!(text(&output.stdout).contains("and not 2"));
}

#[test]
fn results_of_other_checks_are_no_input() {
    let line =
        r#"{"check":"profile-1/member","grade":"passed","failure":null}"#;
    let output = compare(&[RIGHT], line);
    assert_eq!(output.status.code(), Some(2));
    assert!(text(&output.stderr).contains("profile-1/member is not selected"));
}
