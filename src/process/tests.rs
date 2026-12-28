//! Tests of the messages and of the document that describes them.

use {
    super::{
        ProcessError,
        files::Files,
        message::{AnswerMessage, Hello, Request},
    },
    crate::{
        index::CheckKind,
        judge::{Answer, Task},
        product::{Prepared, Reply, prepare},
        rdf::ComparisonLimit,
        suite::Suite,
    },
    serde::de::IgnoredAny,
    std::collections::BTreeMap,
};

const DOCUMENT: &str = include_str!("../../docs/process-protocol.md");

/// The line in the document that starts like this.
fn example(start: &str) -> &'static str {
    DOCUMENT
        .lines()
        .find(|line| line.starts_with(start))
        .unwrap()
}

#[test]
fn the_first_line_of_the_document_is_right() {
    let hello = Hello::parse(example(r#"{"protocol""#).as_bytes()).unwrap();
    assert_eq!(hello.product, "example");
    assert_eq!(hello.tasks, [Task::Consistency, Task::Entailment]);
}

#[test]
fn a_newer_protocol_is_named_even_if_all_else_is_new() {
    let error = Hello::parse(br#"{"protocol": 2, "new": 1}"#).unwrap_err();
    assert!(matches!(error, ProcessError::OtherProtocol {
        found:     2,
        supported: 1,
    }));
}

#[test]
fn every_answer_in_the_document_is_read() {
    let line = example(r#"{"id": 7, "answer""#);
    let reply = AnswerMessage::parse(line.as_bytes(), 7).unwrap();
    assert!(matches!(reply, Reply::Facts {
        contradiction: false,
    }));
    let table = DOCUMENT.split("| Answer | Meaning").nth(1).unwrap();
    let rows = table
        .lines()
        .skip(2)
        .take_while(|line| line.starts_with('|'));
    let mut count = 0;
    for row in rows {
        let cells: Vec<_> = row.split('|').collect();
        for name in cells[1].split('`').skip(1).step_by(2) {
            let more = match name {
                "facts" => r#","contradiction":true"#,
                "different" | "unsupported" => r#","reason":"why""#,
                "error" => r#","error":"limit","reason":"why""#,
                _ => "",
            };
            for field in more
                .split('"')
                .skip(1)
                .step_by(2)
                .filter(|field| field.len() > 5)
            {
                assert!(cells[3].contains(field), "{field} of {name}");
            }
            let line = format!(r#"{{"id":1,"answer":"{name}"{more}}}"#);
            AnswerMessage::parse(line.as_bytes(), 1).unwrap();
            // A field too many or too few is an error.
            let other = if more.is_empty() {
                r#","reason":"why""#
            } else {
                ""
            };
            let line = format!(r#"{{"id":1,"answer":"{name}"{other}}}"#);
            assert!(
                AnswerMessage::parse(line.as_bytes(), 1).is_err(),
                "{line}"
            );
            count += 1;
        }
    }
    assert_eq!(count, 15);
}

#[test]
fn the_document_has_every_task() {
    let table = DOCUMENT.split("| Task | The question").nth(1).unwrap();
    let rows = table
        .lines()
        .skip(2)
        .take_while(|line| line.starts_with('|'));
    let tasks: Vec<Task> = rows
        .map(|row| {
            serde_json::from_str(
                &row.split('`').nth(1).map(|t| format!("\"{t}\"")).unwrap(),
            )
        })
        .collect::<Result<_, _>>()
        .unwrap();
    let mut all: Vec<Task> =
        CheckKind::ALL.into_iter().map(CheckKind::task).collect();
    all.retain(|task| !tasks.contains(task));
    assert!(all.is_empty(), "{all:?}");
}

#[test]
fn a_question_has_the_fields_of_the_document() {
    let profile = "owl2-rl".parse().unwrap();
    let request = Request {
        id:                   7,
        task:                 Task::Entailment,
        profile:              &profile,
        semantics:            None,
        recognized_datatypes: None,
        premise:              None,
        goal:                 None,
        documents:            Vec::new(),
        write_as:             None,
        member_of:            None,
        imports:              Vec::new(),
        facts:                "/tmp/x/facts-7.nq".into(),
    };
    #[allow(clippy::zero_sized_map_values, reason = "only the names count")]
    let names = |line: &str| -> Vec<String> {
        let fields: BTreeMap<String, IgnoredAny> =
            serde_json::from_str(line).unwrap();
        fields.into_keys().collect()
    };
    let written = serde_json::to_string(&request).unwrap();
    assert_eq!(
        names(&written),
        names(example(r#"{"id": 7, "task""#))
    );
}

#[test]
fn long_texts_are_cut() {
    let reason = "é".repeat(5000);
    let line =
        format!(r#"{{"id":1,"answer":"unsupported","reason":"{reason}"}}"#);
    let Reply::Answer(Answer::Unsupported(short)) =
        AnswerMessage::parse(line.as_bytes(), 1).unwrap()
    else {
        panic!("another answer");
    };
    assert_eq!(short.chars().count(), 503);
}

#[tokio::test]
async fn a_document_is_written_once_and_its_name_tells_nothing() {
    let suite = Suite::open_folder("tests/suites/example").await.unwrap();
    let case = suite.index().case(&"chain-1".parse().unwrap()).unwrap();
    let mut files = Files::new().unwrap();
    let mut paths = Vec::new();
    for (id, check) in (1..).zip(&case.checks) {
        let profile = "owl2-rl".parse().unwrap();
        let prepared = prepare(
            &suite,
            case,
            check,
            (&profile, None),
            |media_type| media_type.as_str() == "application/n-triples",
            ComparisonLimit::default(),
        );
        let Ok(Prepared::Ask(mut question, _)) = prepared.await else {
            panic!("{} has no question", check.id);
        };
        let request = files.request(id, &question).await.unwrap();
        paths.push(request.premise.unwrap().path);
        let datatypes = |request: &Request<'_>| {
            let line = serde_json::to_string(request).unwrap();
            line.contains(r#""recognized_datatypes":["urn:d"]"#)
        };
        question.recognized_datatypes = Some(vec!["urn:d".parse().unwrap()]);
        let request = files.request(id, &question).await.unwrap();
        assert!(datatypes(&request));
        let message = serde_json::to_string(&paths).unwrap();
        assert!(!message.contains("chain"), "{message}");
        assert!(!message.contains("premise"), "{message}");
    }
    assert_eq!(paths.len(), 3);
    assert!(
        paths.iter().all(|path| *path == paths[0]),
        "{paths:?}"
    );
    let folder = paths[0].parent().unwrap().to_owned();
    drop(files);
    assert!(!folder.exists());
}
