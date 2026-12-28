//! Tests of checks whose right answer is a report, facts or nodes.

mod products;

use {
    conformance_core::{
        index::{CheckKind, MediaType},
        judge::{Answer, Failure, Grade, ProductErrorKind},
        process::ProcessProduct,
        product::{FactSink, Product, ProductIdentity, Question, Reply},
        runner::{CheckResult, RunOutcome, Runner, Selection},
    },
    products::{Table, arguments, example, known, result_selections},
    std::{fs, process::Command},
};

const PYTHON: &str = if cfg!(windows) { "python" } else { "python3" };

/// Gives the same reply to every question, after these facts.
struct Fixed {
    facts: String,
    reply: Reply,
}

#[allow(
    clippy::unused_async_trait_impl,
    reason = "this product has nothing to wait for"
)]
impl Product for Fixed {
    fn identity(&self) -> Option<ProductIdentity> {
        Some(ProductIdentity {
            name:    "fixed".to_owned(),
            version: "1".to_owned(),
            iri:     None,
        })
    }

    fn reads(&self, _: &MediaType) -> bool { true }

    async fn answer(&self, _: &Question, facts: &mut FactSink) -> Reply {
        facts.send_all(self.facts.as_bytes()).await.unwrap();
        self.reply.clone()
    }
}

/// Runs the only check of a kind.
async fn run(
    product: impl Product,
    kind: CheckKind,
    failures: &[(&str, &str)],
) -> RunOutcome {
    let suite = example().await;
    let index = suite.index();
    let checks = index.cases.iter().flat_map(|case| &case.checks);
    let check = checks.clone().find(|check| check.kind() == kind).unwrap();
    let selection = Selection::new(&suite, check.profiles[0].clone())
        .kinds([kind])
        .known_failures(known(failures));
    Runner::new(product)
        .select(selection)
        .run(&arguments(&[]))
        .await
        .unwrap()
}

fn grade(outcome: &RunOutcome) -> Grade {
    outcome.results()[0].records[0].result.grade().unwrap()
}

fn report() -> String {
    let path = "tests/suites/example/cases/report-1/report.nq";
    fs::read_to_string(path).unwrap()
}

fn without_input(report: &str) -> String {
    let lines = report.lines().filter(|l| !l.contains("urn:conformance:"));
    lines.fold(String::new(), |all, line| all + line + "\n")
}

fn error(kind: ProductErrorKind) -> Reply { Answer::error(kind, "why").into() }

#[tokio::test]
async fn each_way_to_answer_a_validation() {
    let right = report();
    let other_shape =
        right.replace("sourceShape> _:name", "sourceShape> _:friend");
    // Paths inside paths, more than anybody needs.
    let deep = (0..200).fold(
        right.replace(
            "resultPath> <urn:example:name>",
            "resultPath> _:p0",
        ),
        |all, n| {
            let step = "<http://www.w3.org/ns/shacl#inversePath>";
            all + &format!("_:p{n} {step} _:p{} .\n", n + 1)
        },
    );
    let swapped = right.replace("\"false\"", "\"true\"");
    let fixed =
        |facts: &str, reply: Reply| Fixed { facts: facts.to_owned(), reply };
    let failed = Grade::Failed;
    for (what, product, expected) in [
        (
            "the report",
            fixed(&right, Reply::Report),
            Grade::Passed,
        ),
        (
            "another blank node",
            fixed(&other_shape, Reply::Report),
            failed(Failure::ConformanceOnly),
        ),
        (
            "no report, but right",
            fixed("", Answer::DoesNotConform.into()),
            failed(Failure::ConformanceOnly),
        ),
        (
            "no report, and wrong",
            fixed("", Answer::Conforms.into()),
            failed(Failure::WrongAnswer),
        ),
        (
            "it says that it conforms",
            fixed(&swapped, Reply::Report),
            failed(Failure::WrongAnswer),
        ),
        (
            "a failure",
            fixed("", Answer::Failure("why".to_owned()).into()),
            failed(Failure::WrongAnswer),
        ),
        (
            "nothing",
            fixed("", Reply::Report),
            failed(Failure::ErrorInternal),
        ),
        (
            "a path without end",
            fixed(&deep, Reply::Report),
            failed(Failure::ErrorLimit),
        ),
        (
            "facts",
            fixed(&right, Reply::Facts { contradiction: false }),
            failed(Failure::ErrorInternal),
        ),
        (
            "nodes",
            fixed(&right, Reply::Nodes),
            failed(Failure::ErrorInternal),
        ),
        (
            "an answer to something else",
            fixed("", Answer::Same.into()),
            failed(Failure::AnswerToAnotherQuestion),
        ),
    ] {
        let outcome = run(product, CheckKind::Violates, &[]).await;
        assert_eq!(grade(&outcome), expected, "{what}");
        assert_eq!(
            outcome.has_failed(),
            expected != Grade::Passed,
            "{what}"
        );
    }
}

#[tokio::test]
async fn only_a_failure_passes_when_the_shapes_cannot_be_used() {
    let failed = Grade::Failed;
    for kind in [
        CheckKind::ValidateFails,
        CheckKind::DeriveFails,
        CheckKind::EvaluateFails,
    ] {
        for (reply, expected) in [
            (
                Answer::Failure("why".to_owned()).into(),
                Grade::Passed,
            ),
            (
                error(ProductErrorKind::Internal),
                failed(Failure::ErrorInternal),
            ),
            (
                error(ProductErrorKind::Syntax),
                failed(Failure::ErrorSyntax),
            ),
            (
                Answer::Crash("why".to_owned()).into(),
                failed(Failure::Crash),
            ),
            (
                Answer::Unsupported("why".to_owned()).into(),
                Grade::Unsupported,
            ),
        ] {
            let what = format!("{kind}: {reply:?}");
            let product = Fixed { facts: String::new(), reply };
            let outcome = run(product, kind, &[]).await;
            assert_eq!(grade(&outcome), expected, "{what}");
        }
    }
    let product = Fixed { facts: report(), reply: Reply::Report };
    let outcome = run(product, CheckKind::ValidateFails, &[]).await;
    assert_eq!(grade(&outcome), failed(Failure::WrongAnswer));
}

#[tokio::test]
async fn conformance_only_is_shown_apart_and_can_be_known() {
    let product = || {
        Fixed {
            facts: String::new(),
            reply: Answer::DoesNotConform.into(),
        }
    };
    let entry = [("report-1/violates", "conformance-only")];
    let outcome = run(product(), CheckKind::Violates, &entry).await;
    assert!(!outcome.has_failed());
    let earl = outcome.results()[0].to_earl(outcome.identity().unwrap());
    assert!(
        earl.contains("earl:outcome earl:failed"),
        "{earl}"
    );
    assert!(
        earl.contains("\"failed: conformance-only\"@en"),
        "{earl}"
    );
    assert!(earl.contains("\"known failure: r\"@en"), "{earl}");
    // Another way to fail is news.
    let entry = [("report-1/violates", "wrong-answer")];
    let outcome = run(product(), CheckKind::Violates, &entry).await;
    assert!(outcome.has_failed());

    let [validation, ..] = result_selections(&example().await);
    let runner = Runner::new(product()).select(validation);
    let outcome = runner.run(&arguments(&[])).await.unwrap();
    let summary = outcome.summary();
    let row = |kind: &str| -> Vec<String> {
        let line = summary.lines().find(|line| line.starts_with(kind));
        line.unwrap()
            .split_whitespace()
            .map(str::to_owned)
            .collect()
    };
    assert!(
        summary.contains("failed  conformance only"),
        "{summary}"
    );
    // Checks, passed, nothing found, failed, conformance only.
    assert_eq!(row("violates")[1..6], ["1", "0", "0", "0", "1"]);
    assert_eq!(row("conforms")[1..6], ["1", "0", "0", "1", "0"]);
}

#[tokio::test]
async fn the_reports_say_when_nobody_looked_at_the_blank_nodes() {
    let product = Fixed {
        facts: without_input(&report()),
        reply: Reply::Report,
    };
    let outcome = run(product, CheckKind::Violates, &[]).await;
    assert_eq!(grade(&outcome), Grade::Passed);
    let earl = outcome.results()[0].to_earl(outcome.identity().unwrap());
    let note = "identity of the blank nodes not checked: the product did not \
                give its input back";
    assert!(earl.contains(note), "{earl}");
    let [validation, ..] = result_selections(&example().await);
    let outcome = Runner::new(Table)
        .select(validation)
        .run(&arguments(&[]))
        .await
        .unwrap();
    let earl = outcome.results()[0].to_earl(outcome.identity().unwrap());
    assert!(!earl.contains("not checked"), "{earl}");
    assert!(!outcome.summary().contains("not checked"));
}

fn worker(script: &str, arguments: &[&str]) -> ProcessProduct {
    let mut command = Command::new(PYTHON);
    command
        .args(["-I", &format!("tests/worker/{script}")])
        .args(arguments);
    ProcessProduct::new(command)
}

async fn run_all(product: ProcessProduct) -> RunOutcome {
    let runner = result_selections(&example().await)
        .into_iter()
        .fold(Runner::new(product), Runner::select);
    runner.run(&arguments(&[])).await.unwrap()
}

#[tokio::test]
async fn a_process_gives_reports_facts_and_nodes() {
    let outcome = run_all(worker("result_worker.py", &[])).await;
    let records = outcome.results().iter().flat_map(|r| &r.records);
    let results: Vec<_> = records.collect();
    assert_eq!(results.len(), 7);
    for record in results {
        assert_eq!(
            record.result.grade(),
            Some(Grade::Passed),
            "{record:?}"
        );
        assert_eq!(record.unchecked, None);
    }
    let outcome = run_all(worker("result_worker.py", &["without-input"])).await;
    assert!(!outcome.has_failed());
    let summary = outcome.summary();
    assert!(summary.contains("not checked: 1 of"), "{summary}");
}

/// A worker that knows only the older tasks is never asked about the new ones.
#[tokio::test]
async fn an_older_worker_is_not_asked() {
    let outcome = run_all(worker("example_worker.py", &[])).await;
    assert!(!outcome.has_failed());
    for record in outcome.results().iter().flat_map(|r| &r.records) {
        let CheckResult::Graded { grade, answer, .. } = &record.result else {
            panic!("{record:?}")
        };
        assert_eq!(*grade, Grade::Unsupported);
        assert!(
            answer.to_string().contains("example-worker has no "),
            "{answer}"
        );
    }
}
