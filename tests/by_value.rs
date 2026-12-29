//! A case can ask that its nodes are compared by value and datatype. Then the
//! reports say so.

mod products;

use {
    conformance_core::{
        index::{CheckKind, MediaType},
        judge::{Failure, Grade},
        product::{Asked, FactSink, Product, ProductIdentity, Question, Reply},
        runner::{RunOutcome, Runner, Selection},
        suite::Suite,
    },
    products::arguments,
    sha2::{Digest as _, Sha256},
    std::{fs, path::Path},
};

const WHY: &str = "SPARQL names no spelling for this number";
const LIST: &str = "<urn:l> <http://www.w3.org/1999/02/22-rdf-syntax-ns#_1>";

/// A list with one number.
fn number(text: &str, datatype: &str) -> String {
    let xsd = "http://www.w3.org/2001/XMLSchema#";
    format!("{LIST} \"{text}\"^^<{xsd}{datatype}> .\n")
}

/// Gives this list.
struct Fixed(String);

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

    async fn answer(&self, question: &Question, facts: &mut FactSink) -> Reply {
        // All that a question says. It has no word about the comparison.
        let Asked::Evaluation { data: _, expression: _, focus: _, scope: _ } =
            &question.asked
        else {
            panic!("{:?}", question.task())
        };
        facts.send_all(self.0.as_bytes()).await.unwrap();
        Reply::Nodes
    }
}

/// The example suite with one other list, and its check of nodes compared by
/// value if there is a reason.
async fn suite(folder: &Path, expected: &str, why: Option<&str>) -> Suite {
    let example = Path::new("tests/suites/example");
    let nodes = "cases/nodes-1/nodes.nt";
    let hash = |bytes: &[u8]| {
        Sha256::digest(bytes)
            .iter()
            .fold(String::new(), |all, byte| {
                all + &format!("{byte:02x}")
            })
    };
    let mut index = fs::read_to_string(example.join("index.json")).unwrap();
    let old = hash(&fs::read(example.join(nodes)).unwrap());
    assert!(index.contains(&old));
    index = index.replace(&old, &hash(expected.as_bytes()));
    if let Some(why) = why {
        let field = "\"nodes\": \"nodes\"";
        assert_eq!(index.matches(field).count(), 1);
        index = index.replace(
            field,
            &format!("\"by_value\": \"{why}\", {field}"),
        );
    }
    fs::create_dir_all(folder.join("cases/nodes-1")).unwrap();
    fs::write(folder.join("index.json"), index).unwrap();
    fs::write(folder.join(nodes), expected).unwrap();
    let test = "cases/nodes-1/test.nt";
    fs::copy(example.join(test), folder.join(test)).unwrap();
    Suite::open_folder(folder).await.unwrap()
}

async fn run(why: Option<&str>, given: String) -> RunOutcome {
    let folder = tempfile::tempdir().unwrap();
    let suite = suite(folder.path(), &number("4", "decimal"), why).await;
    let checks = suite.index().cases.iter().flat_map(|case| &case.checks);
    let kind = CheckKind::Evaluate;
    let check = checks.clone().find(|check| check.kind() == kind).unwrap();
    // Two checks, because one alone gets no table.
    let selection = Selection::new(&suite, check.profiles[0].clone())
        .kinds([kind, CheckKind::EvaluateFails]);
    Runner::new(Fixed(given))
        .select(selection)
        .run(&arguments(&[]))
        .await
        .unwrap()
}

fn grade(outcome: &RunOutcome) -> Grade {
    let mut records = outcome.results()[0].records.iter();
    let record = records.find(|record| record.kind == CheckKind::Evaluate);
    record.unwrap().result.grade().unwrap()
}

fn earl(outcome: &RunOutcome) -> String {
    outcome.results()[0].to_earl(outcome.identity().unwrap())
}

#[tokio::test]
async fn a_case_that_asks_for_it_is_compared_by_value_and_says_so() {
    let note = format!("compared by value and datatype, not by text: {WHY}");
    // Also when the text happens to be the same.
    for text in ["4.0", "4"] {
        let outcome = run(Some(WHY), number(text, "decimal")).await;
        assert_eq!(grade(&outcome), Grade::Passed, "{text}");
        let earl = earl(&outcome);
        assert!(
            earl.contains("earl:outcome earl:passed"),
            "{earl}"
        );
        assert!(earl.contains(&note), "{earl}");
        let summary = outcome.summary();
        assert!(
            summary.contains("compared by value: 1 of the passed"),
            "{summary}"
        );
    }
    for wrong in [number("4.0", "integer"), number("5", "decimal")] {
        let outcome = run(Some(WHY), wrong.clone()).await;
        assert_eq!(
            grade(&outcome),
            Grade::Failed(Failure::WrongAnswer),
            "{wrong}"
        );
        assert!(earl(&outcome).contains(&note), "{wrong}");
        let summary = outcome.summary();
        assert!(summary.contains("nothing found"), "{summary}");
        assert!(
            !summary.contains("compared by value"),
            "{summary}"
        );
    }
}

#[tokio::test]
async fn without_that_the_text_counts() {
    for (text, right) in [
        ("4.0", Grade::Failed(Failure::WrongAnswer)),
        ("4", Grade::Passed),
    ] {
        let outcome = run(None, number(text, "decimal")).await;
        assert_eq!(grade(&outcome), right, "{text}");
        assert!(!earl(&outcome).contains("by value"));
        assert!(!outcome.summary().contains("by value"));
    }
}
