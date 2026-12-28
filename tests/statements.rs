//! Tests of checks on queries and updates.

mod products;

use {
    conformance_core::{
        index::MediaType,
        judge::{Answer, Failure, Grade},
        process::ProcessProduct,
        product::{FactSink, Product, ProductIdentity, Question, Reply},
        rdf::{ComparisonLimit, Literal, Term},
        runner::{CheckResult, RunOutcome, Runner},
        suite::Suite,
    },
    products::{Table, arguments, example, statement_selections},
    std::process::Command,
};

const PYTHON: &str = if cfg!(windows) { "python" } else { "python3" };

async fn run_all(product: impl Product, suite: &Suite) -> RunOutcome {
    let runner = statement_selections(suite)
        .into_iter()
        .fold(Runner::new(product), Runner::select);
    runner.run(&arguments(&[])).await.unwrap()
}

fn grade(outcome: &RunOutcome, check: &str) -> (Grade, String) {
    let mut records = outcome.results().iter().flat_map(|r| &r.records);
    let record = records.find(|r| r.check.as_str() == check).unwrap();
    match &record.result {
        CheckResult::Graded { grade, answer, .. } => {
            (*grade, answer.to_string())
        },
        CheckResult::NotJudged(why) => panic!("{why}"),
    }
}

fn worker(arguments: &[&str]) -> ProcessProduct {
    let mut command = Command::new(PYTHON);
    command
        .args(["-I", "tests/worker/statement_worker.py"])
        .args(arguments);
    ProcessProduct::new(command)
}

fn assert_all_passed(outcome: &RunOutcome, count: usize) {
    let records: Vec<_> =
        outcome.results().iter().flat_map(|r| &r.records).collect();
    assert_eq!(records.len(), count);
    for record in records {
        let grade = record.result.grade();
        assert_eq!(grade, Some(Grade::Passed), "{record:?}");
    }
    assert!(!outcome.has_failed());
}

#[tokio::test]
async fn right_answers_pass_and_another_spelling_is_named() {
    let suite = example().await;
    let outcome = run_all(Table, &suite).await;
    assert_all_passed(&outcome, 8);
    let summary = outcome.summary();
    assert!(
        summary.contains("another spelling: 1 of"),
        "{summary}"
    );
    let earl = outcome.results()[0].to_earl(outcome.identity().unwrap());
    let note = "a calculated value has another spelling";
    assert_eq!(earl.matches(note).count(), 1, "{earl}");
}

#[tokio::test]
async fn a_process_gives_rows_datasets_and_files() {
    let suite = example().await;
    let outcome = run_all(worker(&[]), &suite).await;
    assert_all_passed(&outcome, 8);
    assert!(!outcome.summary().contains("another spelling"));
    let outcome = run_all(worker(&["without-order"]), &suite).await;
    let (failed, how) = grade(&outcome, "query-1/rows");
    assert_eq!(failed, Grade::Failed(Failure::WrongAnswer));
    assert!(
        how.contains("the rows have another order"),
        "{how}"
    );
}

type Row = Vec<(&'static str, Term)>;

/// Gives the same reply to every question.
#[derive(Clone)]
struct Fixed {
    columns: Vec<&'static str>,
    rows:    Vec<Row>,
    written: &'static str,
    reply:   Reply,
}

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
        if self.reply == Reply::Solutions {
            facts.send_columns(self.columns.clone()).await.unwrap();
            for row in &self.rows {
                facts.send_row(row.clone()).await.unwrap();
            }
        }
        facts.send_written(self.written.as_bytes()).await.unwrap();
        self.reply.clone()
    }
}

fn text(text: &str) -> Term { Literal::string(text).into() }

fn iri(name: &str) -> Term {
    Term::Iri(format!("urn:example:{name}").parse().unwrap())
}

/// The two right rows of the ordered query.
fn right_rows() -> Fixed {
    let decimal = "http://www.w3.org/2001/XMLSchema#decimal".parse().unwrap();
    let half: Term = Literal::typed("0.5", decimal).unwrap().into();
    let blank = |label: &str| Term::Blank(label.parse().unwrap());
    Fixed {
        columns: vec!["person", "name", "friend", "half"],
        rows:    vec![
            vec![
                ("person", blank("a")),
                ("name", text("Ann")),
                ("half", half.clone()),
            ],
            vec![
                ("person", iri("Tom")),
                ("name", text("Tom")),
                ("friend", blank("b")),
                ("half", half),
            ],
        ],
        written: "",
        reply:   Reply::Solutions,
    }
}

#[tokio::test]
async fn each_way_to_answer_a_query_with_rows() {
    let suite = example().await;
    let changed = |change: &dyn Fn(&mut Fixed)| {
        let mut product = right_rows();
        change(&mut product);
        product
    };
    let wrong = Grade::Failed(Failure::WrongAnswer);
    let internal = Grade::Failed(Failure::ErrorInternal);
    for (what, product, expected, says) in [
        ("the rows", right_rows(), Grade::Passed, ""),
        (
            "a column too few",
            changed(&|p| {
                p.columns.remove(2);
                p.rows[1].remove(2);
            }),
            wrong,
            "missing columns: ?friend",
        ),
        (
            "a column too many",
            changed(&|p| p.columns.push("other")),
            wrong,
            "extra columns: ?other",
        ),
        (
            "a row too few",
            changed(&|p| drop(p.rows.pop())),
            wrong,
            "1 rows missing",
        ),
        (
            "a row twice",
            changed(&|p| p.rows.push(p.rows[1].clone())),
            wrong,
            "2 rows extra",
        ),
        (
            "yes",
            changed(&|p| p.reply = Reply::Boolean(true)),
            wrong,
            "yes or no",
        ),
        (
            "facts",
            changed(&|p| p.reply = Reply::Facts { contradiction: false }),
            wrong,
            "facts where",
        ),
        (
            "a failure",
            changed(&|p| p.reply = Answer::Failure("why".into()).into()),
            wrong,
            "why",
        ),
        (
            "a column that isn't in the head",
            changed(&|p| p.rows[0].push(("other", text("a")))),
            internal,
            "not in the head",
        ),
        (
            "a file",
            changed(&|p| p.reply = Reply::Written),
            internal,
            "no answer to this question",
        ),
        (
            "nodes",
            changed(&|p| p.reply = Reply::Nodes),
            internal,
            "no answer to this question",
        ),
    ] {
        let outcome = run_all(product, &suite).await;
        let (given, how) = grade(&outcome, "query-1/rows");
        assert_eq!(given, expected, "{what}: {how}");
        assert!(how.contains(says), "{what}: {how}");
        // The same rows are no answer where a failure is right.
        let (given, _) = grade(&outcome, "query-1/query-fails");
        assert!(matches!(given, Grade::Failed(_) | Grade::Passed));
        assert_eq!(
            given == Grade::Passed,
            what == "a failure",
            "{what}"
        );
    }
}

/// The columns of CSV have an order, but they are compared by their name.
#[tokio::test]
async fn each_way_to_write_a_result() {
    let suite = example().await;
    for (written, says) in [
        (
            "person,name\n_:q,Ann\nurn:example:Tom,Tom\n",
            None,
        ),
        (
            "name,person\nTom,urn:example:Tom\nAnn,_:q\n",
            None,
        ),
        (
            "person,name\nAnn,_:q\nTom,urn:example:Tom\n",
            Some("2 rows missing"),
        ),
        (
            "name\nTom\nAnn\n",
            Some("missing columns: ?person"),
        ),
        (
            "name,person,x\nTom,urn:example:Tom,\nAnn,_:q,\n",
            Some("extra columns: ?x"),
        ),
        (
            "name,person\nTom\n",
            Some("not in the format: line 2"),
        ),
        ("", Some("not in the format")),
    ] {
        let reply = Reply::Written;
        let product = Fixed { written, reply, ..right_rows() };
        let outcome = run_all(product, &suite).await;
        let (given, how) = grade(&outcome, "query-1/csv");
        match says {
            None => assert_eq!(given, Grade::Passed, "{how}"),
            Some(says) => {
                let wrong = Grade::Failed(Failure::WrongAnswer);
                assert_eq!(given, wrong, "{written}");
                assert!(how.contains(says), "{how}");
            },
        }
    }
}

#[tokio::test]
async fn a_long_value_is_cut_in_the_message() {
    let mut product = right_rows();
    product.rows[1][1].1 = text(&"é".repeat(1_000_000));
    let outcome = run_all(product, &example().await).await;
    let (given, how) = grade(&outcome, "query-1/rows");
    assert_eq!(given, Grade::Failed(Failure::WrongAnswer));
    assert!(how.chars().count() < 11_000);
}

/// It is neither a pass nor a failure, but nobody may miss it.
#[tokio::test]
async fn not_decided_is_shown_apart() {
    let suite = example().await;
    let limit = ComparisonLimit { steps: 0, ..ComparisonLimit::default() };
    let runner = statement_selections(&suite)
        .into_iter()
        .fold(Runner::new(Table), Runner::select)
        .comparison_limit(limit);
    let outcome = runner.run(&arguments(&[])).await.unwrap();
    for (check, expected) in [
        ("query-1/rows", Grade::NotDecided),
        // Here nothing has to be matched.
        ("query-1/ask", Grade::Passed),
    ] {
        assert_eq!(grade(&outcome, check).0, expected, "{check}");
    }
    assert!(outcome.has_failed());
    let summary = outcome.summary();
    assert!(summary.contains("not decided: 4 of"), "{summary}");
    let earl = outcome.results()[0].to_earl(outcome.identity().unwrap());
    assert_eq!(earl.matches("earl:cantTell").count(), 4, "{earl}");
    assert!(
        earl.contains("not decided: no result after 0 steps"),
        "{earl}"
    );
}

/// A product that doesn't look at the errors of the sink, and answers with what
/// came before them.
struct Careless {
    columns: Vec<Vec<&'static str>>,
    rows:    Vec<Row>,
}

impl Product for Careless {
    fn identity(&self) -> Option<ProductIdentity> { right_rows().identity() }

    fn reads(&self, _: &MediaType) -> bool { true }

    async fn answer(&self, _: &Question, facts: &mut FactSink) -> Reply {
        for columns in &self.columns {
            drop(facts.send_columns(columns.clone()).await);
        }
        for row in &self.rows {
            drop(facts.send_row(row.clone()).await);
        }
        Reply::Solutions
    }
}

#[tokio::test]
async fn an_error_that_a_product_ignores_is_no_pass() {
    let suite = example().await;
    let all = vec!["person", "name", "friend", "half"];
    let twice = vec!["person", "name", "friend", "half", "name"];
    let internal = Grade::Failed(Failure::ErrorInternal);
    for (columns, expected, says) in [
        (vec![all.clone()], Grade::Passed, ""),
        (vec![twice], internal, "\"name\" is there twice"),
        (
            vec![all.clone(), all.clone()],
            internal,
            "sent before",
        ),
    ] {
        let outcome = run_all(
            Careless { columns, rows: right_rows().rows },
            &suite,
        )
        .await;
        let (given, how) = grade(&outcome, "query-1/rows");
        assert_eq!(given, expected, "{how}");
        assert!(how.contains(says), "{how}");
    }
    // The right rows, and only then too many facts.
    let limit = ComparisonLimit { facts: 30, ..ComparisonLimit::default() };
    let mut rows = right_rows().rows;
    rows.push(rows[1].clone());
    let product = Careless { columns: vec![all], rows };
    let runner = statement_selections(&suite)
        .into_iter()
        .fold(Runner::new(product), Runner::select)
        .comparison_limit(limit);
    let outcome = runner.run(&arguments(&[])).await.unwrap();
    let (given, how) = grade(&outcome, "query-1/rows");
    assert_eq!(given, Grade::Failed(Failure::ErrorLimit), "{how}");
}

/// A query has no place for a contradiction, so to say one is a mistake of the
/// worker.
#[tokio::test]
async fn a_query_has_no_contradiction() {
    let reply = Reply::Facts { contradiction: true };
    let product = Fixed { reply, ..right_rows() };
    let outcome = run_all(product, &example().await).await;
    for check in ["query-1/rows", "query-1/graph", "update-1/update"] {
        let (given, how) = grade(&outcome, check);
        assert_eq!(
            given,
            Grade::Failed(Failure::ErrorProtocol),
            "{how}"
        );
    }
}
