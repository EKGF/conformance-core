//! The right answers to the queries and updates of the example suite.

use {
    conformance_core::{
        judge::Answer,
        product::{Asked, FactSink, Question, Reply, StatementInput},
        rdf::{Literal, Term},
    },
    std::fs,
    tokio::io::AsyncReadExt,
};

/// A blank node with a label that the suite doesn't have.
fn blank(label: &str) -> Term {
    Term::Blank(format!("my-{label}").parse().unwrap())
}

fn iri(name: &str) -> Term {
    Term::Iri(format!("urn:example:{name}").parse().unwrap())
}

fn string(text: &str) -> Term { Literal::string(text).into() }

/// A decimal in a spelling that the suite doesn't have.
fn half() -> Term {
    let decimal = "http://www.w3.org/2001/XMLSchema#decimal";
    Literal::typed("0.50", decimal.parse().unwrap())
        .unwrap()
        .into()
}

async fn send_rows(facts: &mut FactSink) -> Reply {
    // The order of the columns doesn't count.
    let columns = ["half", "friend", "name", "person"];
    facts.send_columns(columns).await.unwrap();
    let ann = [
        ("person", blank("x")),
        ("name", string("Ann")),
        ("half", half()),
    ];
    let tom = [
        ("person", iri("Tom")),
        ("name", string("Tom")),
        ("friend", blank("y")),
        ("half", half()),
    ];
    facts.send_row(ann).await.unwrap();
    facts.send_row(tom).await.unwrap();
    Reply::Solutions
}

/// Sends the facts of a file of the suite with other labels.
async fn send_facts(path: &str, graph: &str, facts: &mut FactSink) {
    let path = format!("tests/suites/example/cases/{path}.nt");
    let text = fs::read_to_string(path).unwrap();
    let text = text.replace("_:", "_:my-").replace(" .\n", graph);
    facts.send_all(text.as_bytes()).await.unwrap();
}

async fn text(statement: &StatementInput) -> String {
    let mut text = String::new();
    let mut file = statement.text.open().await.unwrap();
    file.read_to_string(&mut text).await.unwrap();
    text
}

/// The answer to a question about a query or an update.
pub async fn answer(question: &Question, facts: &mut FactSink) -> Reply {
    let failure = |why: &str| Answer::Failure(why.to_owned()).into();
    match &question.asked {
        Asked::Querying(query) => {
            assert_eq!(query.dataset.len(), 2);
            let text = text(query).await;
            if text.contains("SERVICE") {
                failure("no such endpoint")
            } else if text.contains("ASK") {
                Reply::Boolean(false)
            } else if text.contains("CONSTRUCT") {
                send_facts("query-1/graph-result", " .\n", facts).await;
                Reply::Facts { contradiction: false }
            } else {
                send_rows(facts).await
            }
        },
        Asked::Updating(update) => {
            if text(update).await.contains("CREATE") {
                return failure("the graph is there already");
            }
            let friends = " <urn:example:friends> .\n";
            send_facts("update-1/new-people", " .\n", facts).await;
            send_facts("update-1/new-friends", friends, facts).await;
            Reply::Facts { contradiction: false }
        },
        Asked::ResultWriting { write_as, .. } => {
            let file = if write_as.as_str() == "text/csv" {
                "person,name\n_:x,Ann\nurn:example:Tom,\"Tom\"\n"
            } else {
                r#"{"head": {"vars": ["person", "name"]},
                    "results": {"bindings": [
                      {"person": {"type": "bnode", "value": "x"},
                       "name": {"type": "literal", "value": "Ann"}},
                      {"person": {"type": "uri", "value": "urn:example:Tom"},
                       "name": {"type": "literal", "value": "Tom"}}]}}"#
            };
            facts.send_written(file.as_bytes()).await.unwrap();
            Reply::Written
        },
        other => panic!("{other:?} is about no statement"),
    }
}
