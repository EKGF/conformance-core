//! Tests of products that run as a process, with workers in Python.

mod products;

use {
    conformance_core::{
        Arguments,
        index::{CheckKind, MediaType},
        judge::{Answer, ErratumAnswer, Failure, Grade},
        process::ProcessProduct,
        product::{FactSink, Product, ProductIdentity, Question, Reply},
        runner::{CheckResult, RunOutcome, Runner, Selection},
    },
    products::{example, selections},
    std::{
        fs,
        path::Path,
        process::{Child, Command, Stdio},
        time::{Duration, Instant},
    },
};

/// The command that starts Python has another name on Windows.
const PYTHON: &str = if cfg!(windows) { "python" } else { "python3" };
const EVIL: &str = "clash-1/inconsistent";

fn worker(script: &str, arguments: &[&str]) -> ProcessProduct {
    let mut command = Command::new(PYTHON);
    command
        .arg("-I")
        .arg(format!("tests/worker/{script}"))
        .args(arguments);
    ProcessProduct::new(command)
}

async fn run(product: impl Product, selection: Selection) -> RunOutcome {
    let runner = Runner::new(product)
        .time_limit(Duration::from_secs(4))
        .select(selection);
    runner.run(&Arguments::from_iter(["test"])).await.unwrap()
}

/// Runs four checks. The worker makes trouble at one of them.
async fn trouble(way: &str, log: &Path) -> RunOutcome {
    let [logic, ..] = selections(&example().await);
    let product = worker("trouble_worker.py", &[way, log.to_str().unwrap()])
        .start_limit(Duration::from_secs(20))
        .max_facts(1024 * 1024);
    let kinds = [
        CheckKind::Consistent,
        CheckKind::Inconsistent,
        CheckKind::NotEntails,
    ];
    run(product, logic.kinds(kinds)).await
}

/// The grade and the answer of one check.
fn result(outcome: &RunOutcome, check: &str) -> (Grade, String) {
    let records = &outcome.results()[0].records;
    let record = records
        .iter()
        .find(|record| record.check.as_str() == check)
        .unwrap();
    match &record.result {
        CheckResult::Graded { grade, answer, .. } => {
            (*grade, answer.to_string())
        },
        CheckResult::NotJudged(why) => panic!("{why}"),
    }
}

#[cfg(unix)]
fn is_alive(id: &str) -> bool {
    let mut command = Command::new("ps");
    command.args(["-o", "stat=", "-p", id]);
    let state = String::from_utf8(command.output().unwrap().stdout).unwrap();
    // The state Z is a process that ended, but that nobody has asked about yet.
    !state.trim().is_empty() && !state.contains('Z')
}

#[cfg(windows)]
fn is_alive(id: &str) -> bool {
    let mut command = Command::new("tasklist");
    command.args(["/NH", "/FO", "CSV", "/FI", &format!("PID eq {id}")]);
    let list = command.output().unwrap().stdout;
    String::from_utf8_lossy(&list).contains(&format!("\"{id}\""))
}

#[tokio::test]
async fn a_worker_is_judged_by_its_facts() {
    let [logic, ..] = selections(&example().await);
    let outcome = run(worker("example_worker.py", &[]), logic).await;
    assert!(!outcome.has_failed());
    assert_eq!(outcome.identity().unwrap().name, "example-worker");
    for (check, grade) in [
        ("chain-1/consistent", Grade::PassedNothingFound),
        ("chain-1/entails", Grade::Passed),
        ("chain-1/not-entails", Grade::PassedNothingFound),
        ("clash-1/inconsistent", Grade::Passed),
        ("closure-1/closure", Grade::Passed),
        (
            "erratum-1/entails",
            Grade::Erratum(ErratumAnswer::AsCorrected),
        ),
        ("import-1/entails", Grade::Passed),
        ("something-1/entails", Grade::Passed),
        (
            "something-1/not-entails",
            Grade::PassedNothingFound,
        ),
    ] {
        assert_eq!(result(&outcome, check).0, grade, "{check}");
    }
}

#[tokio::test]
async fn what_the_worker_does_not_claim_is_not_supported() {
    let suite = example().await;
    let [_, membership, _] = selections(&suite);
    let outcome = run(worker("example_worker.py", &[]), membership).await;
    assert_eq!(
        result(&outcome, "profile-1/member").0,
        Grade::Unsupported
    );
    let direct = Selection::new(&suite, "owl2-rl".parse().unwrap())
        .semantics("owl2-direct-semantics".parse().unwrap());
    let outcome = run(worker("example_worker.py", &[]), direct).await;
    let (grade, answer) = result(&outcome, "chain-1/entails");
    assert_eq!(grade, Grade::Unsupported);
    assert!(
        answer.contains("owl2-direct-semantics"),
        "{answer}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_trouble_is_named_and_the_run_goes_on() {
    use Failure::{Crash, ErrorLimit, ErrorProtocol, NothingFound};
    let folder = tempfile::tempdir().unwrap();
    for (way, failure, text) in [
        ("wrong-json", ErrorProtocol, "{nonsense"),
        ("stdout", ErrorProtocol, "Loading rules"),
        ("wrong-id", ErrorProtocol, "another id"),
        ("unknown-field", ErrorProtocol, "mood"),
        ("unknown-answer", ErrorProtocol, "perhaps"),
        (
            "missing-field",
            ErrorProtocol,
            "needs other fields",
        ),
        ("two-answers", ErrorProtocol, "more than one line"),
        ("crash", Crash, "the engine is broken"),
        ("exit", Crash, ": 3"),
        ("long-line", ErrorProtocol, "a line of more than"),
        ("loud", NothingFound, ""),
        ("no-facts", ErrorProtocol, "facts"),
        ("bad-facts", ErrorProtocol, "line 1"),
        (
            "too-many-facts",
            ErrorLimit,
            "more than 1048576 bytes",
        ),
        ("error", ErrorLimit, "full"),
    ] {
        let outcome = trouble(way, &folder.path().join("log")).await;
        let (grade, answer) = result(&outcome, EVIL);
        assert_eq!(grade, Grade::Failed(failure), "{way}: {answer}");
        assert!(answer.contains(text), "{way}: {answer}");
        for other in [
            "chain-1/consistent",
            "chain-1/not-entails",
            "something-1/not-entails",
        ] {
            assert_eq!(
                result(&outcome, other).0,
                Grade::PassedNothingFound,
                "{way}: {other}"
            );
        }
    }
}

/// Nobody can tell a line that comes too late from an answer to the next
/// question. Depending on the moment, a new process is started or the next
/// question fails. But the line is never taken for an answer.
#[tokio::test]
async fn a_line_that_comes_late_is_never_an_answer() {
    let folder = tempfile::tempdir().unwrap();
    let outcome = trouble("late-line", folder.path()).await;
    assert_eq!(
        result(&outcome, EVIL).0,
        Grade::Failed(Failure::NothingFound)
    );
    let (grade, answer) = result(&outcome, "something-1/not-entails");
    assert!(
        grade == Grade::PassedNothingFound ||
            (grade == Grade::Failed(Failure::ErrorProtocol) &&
                answer.contains("one more thing")),
        "{answer}"
    );
}

/// Waits before each question, so that a late line has arrived by then.
struct Patient(ProcessProduct);

impl Product for Patient {
    fn identity(&self) -> Option<ProductIdentity> { self.0.identity() }

    fn reads(&self, media_type: &MediaType) -> bool { self.0.reads(media_type) }

    async fn answer(&self, question: &Question, facts: &mut FactSink) -> Reply {
        self.0.answer(question, facts).await
    }

    async fn prepare(&self) -> Result<(), Answer> {
        tokio::time::sleep(Duration::from_secs(1)).await;
        self.0.prepare().await
    }

    fn one_at_a_time(&self) -> bool { self.0.one_at_a_time() }

    async fn finish(&self) { self.0.finish().await; }
}

#[tokio::test]
async fn a_late_line_between_two_questions_gives_a_new_process() {
    let [logic, ..] = selections(&example().await);
    let product = Patient(worker("trouble_worker.py", &[
        "late-line",
        "unused",
    ]));
    let kinds = [CheckKind::Inconsistent, CheckKind::NotEntails];
    let outcome = run(product, logic.kinds(kinds)).await;
    let (grade, answer) = result(&outcome, "something-1/not-entails");
    assert_eq!(grade, Grade::PassedNothingFound, "{answer}");
}

#[tokio::test]
async fn a_process_that_does_not_start_well_is_given_up() {
    let folder = tempfile::tempdir().unwrap();
    for (way, failure, text) in [
        (
            "other-protocol",
            Failure::ErrorProtocol,
            "protocol 9",
        ),
        ("bad-hello", Failure::ErrorProtocol, "Welcome!"),
        ("no-start", Failure::Crash, "no license"),
    ] {
        let outcome = trouble(way, folder.path()).await;
        let answers: Vec<_> = outcome.results()[0]
            .records
            .iter()
            .map(|record| result(&outcome, record.check.as_str()))
            .collect();
        assert_eq!(answers.len(), 4);
        // Three times the reason, then no more starts.
        let named = answers.iter().filter(|(grade, answer)| {
            *grade == Grade::Failed(failure) && answer.contains(text)
        });
        assert_eq!(named.count(), 3, "{way}: {answers:?}");
        let given_up = answers
            .iter()
            .filter(|(_, answer)| answer.contains("not started again"));
        assert_eq!(given_up.count(), 1, "{way}: {answers:?}");
    }
    let missing = ProcessProduct::new(Command::new("/no/such/program"));
    let [logic, ..] = selections(&example().await);
    let outcome = run(missing, logic.kinds([CheckKind::Consistent])).await;
    let (grade, answer) = result(&outcome, "chain-1/consistent");
    assert_eq!(grade, Grade::Failed(Failure::Crash));
    assert!(answer.contains("can't be started"), "{answer}");
}

#[tokio::test]
async fn a_silent_start_does_not_take_for_ever() {
    let folder = tempfile::tempdir().unwrap();
    let product = worker("trouble_worker.py", &[
        "silent",
        folder.path().to_str().unwrap(),
    ])
    .start_limit(Duration::from_millis(300));
    let [logic, ..] = selections(&example().await);
    let outcome = run(product, logic.kinds([CheckKind::Consistent])).await;
    let (grade, answer) = result(&outcome, "chain-1/consistent");
    assert_eq!(grade, Grade::Failed(Failure::Crash));
    assert!(answer.contains("said nothing"), "{answer}");
}

/// A process that the runner knows nothing about. It ends with the test, also
/// when that fails.
struct Stranger(Child);

impl Stranger {
    fn start() -> Self {
        let mut command = Command::new(PYTHON);
        command.args(["-I", "-c", "import time; time.sleep(60)"]);
        Self(
            command
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        )
    }
}

impl Drop for Stranger {
    fn drop(&mut self) {
        // Nothing to do when it has ended already.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The worker that hangs is stopped, on Unix with its own child. A process that
/// is none of our business stays.
#[tokio::test]
async fn only_our_own_processes_are_stopped() {
    let folder = tempfile::tempdir().unwrap();
    let log = folder.path().join("log");
    let stranger = Stranger::start();
    let outcome = trouble("hang", &log).await;
    assert_eq!(
        result(&outcome, EVIL).0,
        Grade::Failed(Failure::TimeLimit)
    );
    assert_eq!(
        result(&outcome, "something-1/not-entails").0,
        Grade::PassedNothingFound
    );
    let ids = fs::read_to_string(&log).unwrap();
    let [worker, child] = ids.lines().collect::<Vec<_>>()[..] else {
        panic!("not two processes: {ids}");
    };
    if cfg!(windows) {
        // The runner does not reach the child here, so the test stops it.
        let mut stop = Command::new("taskkill");
        stop.args(["/F", "/PID", child]);
        assert!(stop.output().unwrap().status.success());
    }
    let started = Instant::now();
    while is_alive(worker) || is_alive(child) {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "still there: {ids}"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(is_alive(&stranger.0.id().to_string()));
}
