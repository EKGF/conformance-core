//! Tests of what a product gets and of the answers that its facts give.

use {
    super::{Asked, FactSink, Judged, Prepared, Question, Sent, prepare},
    crate::{
        index::{
            Case,
            CheckQuestion,
            DocumentChoice,
            DocumentName,
            DocumentPart,
            Import,
            Index,
            MediaType,
        },
        judge::{Answer, ProductErrorKind},
        rdf::ComparisonLimit,
        suite::Suite,
    },
};

mod roles;
mod same_input;

const TRIPLES: &str = "application/n-triples";

async fn prepared(
    check: &str,
    reads: &[&str],
    limit: ComparisonLimit,
) -> Prepared {
    let suite = Suite::open_folder("tests/suites/example").await.unwrap();
    prepared_from(&suite, check, reads, limit).await
}

async fn prepared_from(
    suite: &Suite,
    check: &str,
    reads: &[&str],
    limit: ComparisonLimit,
) -> Prepared {
    let (case, _) = check.split_once('/').unwrap();
    let case = suite.index().case(&case.parse().unwrap()).unwrap();
    let check = case.checks.iter().find(|c| c.id.as_str() == check).unwrap();
    let profile = "owl2-rl".parse().unwrap();
    let reads = |media_type: &MediaType| reads.contains(&media_type.as_str());
    prepare(suite, case, check, (&profile, None), reads, limit)
        .await
        .unwrap()
}

async fn asked(check: &str, reads: &[&str]) -> (Question, FactSink) {
    match prepared(check, reads, ComparisonLimit::default()).await {
        Prepared::Ask(question, sink) => (*question, sink),
        Prepared::Unreadable(why) => panic!("{why}"),
    }
}

async fn judged(check: &str, facts: &str, contradiction: bool) -> Judged {
    let (_, mut sink) = asked(check, &[TRIPLES, "text/turtle"]).await;
    sink.send_all(facts.as_bytes()).await.unwrap();
    sink.judge(Sent::Facts { contradiction })
}

fn iri(name: &str) -> String {
    match name {
        "type" => {
            "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>".to_owned()
        },
        "sub" => "<http://www.w3.org/2000/01/rdf-schema#subClassOf>".to_owned(),
        _ if name.starts_with("_:") => name.to_owned(),
        _ => format!("<urn:example:{name}>"),
    }
}

fn fact(s: &str, p: &str, o: &str) -> String {
    format!("{} {} {} .\n", iri(s), iri(p), iri(o))
}

#[tokio::test]
async fn the_document_that_counts_comes_first() {
    let premise = |question: &Question| {
        match &question.asked {
            Asked::Consistency { premise } => premise.media_type().to_string(),
            other => panic!("{other:?}"),
        }
    };
    let (both, _) =
        asked("chain-1/consistent", &[TRIPLES, "text/turtle"]).await;
    assert_eq!(premise(&both), "text/turtle");
    let (triples, _) = asked("chain-1/consistent", &[TRIPLES]).await;
    assert_eq!(premise(&triples), TRIPLES);
}

#[tokio::test]
async fn a_document_that_the_product_can_not_read_is_not_supported() {
    for check in [
        "chain-1/consistent",
        "syntax-1/read",
        "profile-1/member",
        "import-1/entails",
    ] {
        let result =
            prepared(check, &["text/other"], ComparisonLimit::default()).await;
        assert!(
            matches!(result, Prepared::Unreadable(_)),
            "{check}"
        );
    }
    // A question about syntax is never asked with another version.
    let result = prepared(
        "syntax-1/read",
        &[TRIPLES],
        ComparisonLimit::default(),
    )
    .await;
    assert!(matches!(result, Prepared::Unreadable(_)));
}

#[tokio::test]
async fn a_goal_that_only_the_runner_can_read_is_left_out() {
    let (question, _) = asked("chain-1/entails", &["text/turtle"]).await;
    assert!(matches!(question.asked, Asked::Entailment {
        goal: None,
        ..
    }));
    let (question, _) = asked("chain-1/entails", &[TRIPLES]).await;
    assert!(matches!(question.asked, Asked::Entailment {
        goal: Some(_),
        ..
    }));
}

#[tokio::test]
async fn imports_come_with_the_question() {
    let (question, _) = asked("import-1/entails", &[TRIPLES]).await;
    assert_eq!(
        question.imports[0].iri.as_str(),
        "http://example.org/cats"
    );
}

/// The case of the example with some changes, in a folder of its own.
async fn changed(
    case: &str,
    edit: impl FnOnce(&mut Case),
) -> (tempfile::TempDir, Suite) {
    let folder = tempfile::tempdir().unwrap();
    let example = std::path::Path::new("tests/suites/example");
    let files = folder.path().join("cases").join(case);
    std::fs::create_dir_all(&files).unwrap();
    for file in std::fs::read_dir(example.join("cases").join(case)).unwrap() {
        let file = file.unwrap();
        std::fs::copy(file.path(), files.join(file.file_name())).unwrap();
    }
    let index = std::fs::read(example.join("index.json")).unwrap();
    let mut index = Index::from_json(&index).unwrap();
    index.cases.retain(|one| one.id.as_str() == case);
    edit(&mut index.cases[0]);
    let index = index.to_json().unwrap();
    std::fs::write(folder.path().join("index.json"), index).unwrap();
    let suite = Suite::open_folder(folder.path()).await.unwrap();
    (folder, suite)
}

async fn asked_after(
    check: &str,
    edit: impl FnOnce(&mut Case),
) -> Result<Question, String> {
    let (_folder, suite) =
        changed(check.split('/').next().unwrap(), edit).await;
    let limit = ComparisonLimit::default();
    match prepared_from(&suite, check, &[TRIPLES], limit).await {
        Prepared::Ask(question, _) => Ok(*question),
        Prepared::Unreadable(why) => Err(why),
    }
}

fn import(iri: &str, document: Option<&str>) -> Import {
    Import {
        iri:      iri.parse().unwrap(),
        document: document.map(|name| name.parse().unwrap()),
        reason:   document.is_none().then(|| "not free".to_owned()),
    }
}

#[tokio::test]
async fn the_datatypes_come_with_the_question() {
    let integer = "http://www.w3.org/2001/XMLSchema#integer";
    for (check, expected) in [
        (
            "number-1/entails",
            Some(vec![integer.parse().unwrap()]),
        ),
        ("number-1/not-entails", Some(Vec::new())),
        ("chain-1/entails", None),
    ] {
        let (question, _) = asked(check, &[TRIPLES]).await;
        assert_eq!(question.recognized_datatypes, expected, "{check}");
    }
}

#[tokio::test]
async fn the_sources_are_the_premise_and_its_imports_each_once() {
    let paths = |question: &Question| -> Vec<String> {
        let sources = question.sources();
        sources
            .iter()
            .map(|s| s.document().path.to_string())
            .collect()
    };
    let both = ["cases/import-1/premise.nt", "cases/import-1/cats.nt"]
        .map(String::from);
    let (question, _) = asked("import-1/entails", &[TRIPLES]).await;
    assert_eq!(paths(&question), both);
    assert_eq!(question.missing_imports.len(), 0);
    // One leads back to the premise, one is a second address, and one is not in
    // the suite.
    let question = asked_after("import-1/entails", |case| {
        case.imports.extend([
            import("http://example.org/tom", Some("premise")),
            import("http://example.org/c", Some("cats")),
            import("http://example.org/dogs", None),
        ]);
    });
    let question = question.await.unwrap();
    assert_eq!(question.imports.len(), 3);
    assert_eq!(question.missing_imports, [
        "http://example.org/dogs".parse().unwrap()
    ]);
    assert_eq!(paths(&question), both);
    let (reading, _) = asked("syntax-1/read", &["text/turtle"]).await;
    assert!(reading.sources().is_empty());
}

#[tokio::test]
async fn an_import_of_the_premise_is_the_version_that_the_product_gets() {
    // This case has its premise in Turtle and in N-Triples.
    let question = asked_after("chain-1/entails", |case| {
        // The same file, but published at another address.
        let mut again = case.documents[1].clone();
        again.name = "again".parse().unwrap();
        again.base = Some("http://example.org/again".parse().unwrap());
        case.documents.push(again);
        case.imports.extend([
            import("http://example.org/self", Some("premise")),
            import("http://example.org/again", Some("again")),
        ]);
    });
    let question = question.await.unwrap();
    let sources = question.sources();
    assert_eq!(sources.len(), 2);
    assert!(sources[0].base().is_none());
    assert_eq!(sources[0].media_type().as_str(), TRIPLES);
    let base = sources[1].base().unwrap();
    assert_eq!(base.as_str(), "http://example.org/again");
}

#[tokio::test]
async fn a_part_is_never_a_version_of_its_document() {
    let ask = async |part| {
        let question = asked_after("syntax-1/read", |case| {
            let good: DocumentName = "good".parse().unwrap();
            let conversion = case.documents[1].derived_from.as_mut().unwrap();
            conversion.part = part;
            assert_eq!(case.as_facts(&good).is_some(), part.is_none());
            case.checks.truncate(1);
            // A question about logic takes a conversion too.
            case.checks[0].question = CheckQuestion::Consistent {
                premise: DocumentChoice {
                    normative:    good,
                    alternatives: Vec::new(),
                },
            };
        });
        question.await.map(drop)
    };
    assert_eq!(ask(None).await, Ok(()));
    let why = ask(Some(DocumentPart::ExpectedReport)).await.unwrap_err();
    assert!(
        why.contains("reads none of: text/turtle"),
        "{why}"
    );
}

#[tokio::test]
async fn facts_become_answers() {
    let animal = fact("Tom", "type", "Animal");
    assert_eq!(
        judged("chain-1/entails", &animal, false).await.answer,
        Answer::Proved
    );
    let nothing = judged("chain-1/entails", "", false).await;
    assert_eq!(nothing.answer, Answer::NotDerived);
    assert!(nothing.detail.unwrap().contains("Animal"));
    // From a contradiction follows everything.
    assert_eq!(
        judged("chain-1/entails", "", true).await.answer,
        Answer::Proved
    );
    assert_eq!(
        judged("clash-1/inconsistent", "", true).await.answer,
        Answer::Inconsistent
    );
    assert_eq!(
        judged("clash-1/inconsistent", "", false).await.answer,
        Answer::NoneFound
    );
}

#[tokio::test]
async fn a_closure_must_be_exact() {
    let right = fact("Cat", "sub", "Animal") + &fact("_:q", "type", "Cat");
    let all = right.clone() + &fact("_:q", "type", "Animal");
    assert_eq!(
        judged("closure-1/closure", &all, false).await.answer,
        Answer::ExpectedResult
    );
    for wrong in [right, all + &fact("Cat", "sub", "Cat")] {
        let answer = judged("closure-1/closure", &wrong, false).await.answer;
        assert!(
            matches!(answer, Answer::OtherResult(_)),
            "{answer}"
        );
    }
}

#[tokio::test]
async fn the_suite_compares_what_was_read_when_it_can() {
    let right = fact("Tom", "likes", "Fish") + &fact("Tom", "likes", "Milk");
    for check in ["syntax-1/read", "syntax-1/write"] {
        assert_eq!(
            judged(check, &right, false).await.answer,
            Answer::ExpectedResult
        );
        assert!(matches!(
            judged(check, "", false).await.answer,
            Answer::OtherResult(_)
        ));
    }
    assert_eq!(
        judged("syntax-2/refuse", "", false).await.answer,
        Answer::Accepted
    );
}

#[tokio::test]
async fn facts_do_not_answer_every_question() {
    for check in ["syntax-1/same", "profile-1/member"] {
        let answer = judged(check, "", false).await.answer;
        assert!(
            matches!(&answer, Answer::Error(e) if e.kind == ProductErrorKind::Internal)
        );
    }
}

#[tokio::test]
async fn a_product_that_ignores_a_full_sink_gets_an_error() {
    let limit = ComparisonLimit { facts: 3, ..ComparisonLimit::default() };
    let Prepared::Ask(_, mut sink) =
        prepared("closure-1/closure", &[TRIPLES], limit).await
    else {
        panic!()
    };
    let many: String =
        (0..5).map(|n| fact("a", "b", &format!("c{n}"))).collect();
    assert!(sink.send_all(many.as_bytes()).await.is_err());
    assert!(sink.send_all(fact("a", "b", "c").as_bytes()).await.is_err());
    let answer = sink.judge(Sent::Facts { contradiction: false }).answer;
    assert!(
        matches!(&answer, Answer::Error(e) if e.kind == ProductErrorKind::Limit),
        "{answer}"
    );
}
