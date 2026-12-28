//! Tests of what a product gets and of the answers that its facts give.

use {
    super::{Asked, FactSink, Judged, Prepared, Question, prepare},
    crate::{
        index::MediaType,
        judge::{Answer, ProductErrorKind},
        rdf::ComparisonLimit,
        suite::Suite,
    },
};

const TRIPLES: &str = "application/n-triples";

async fn prepared(
    check: &str,
    reads: &[&str],
    limit: ComparisonLimit,
) -> Prepared {
    let suite = Suite::open_folder("tests/suites/example").await.unwrap();
    let (case, _) = check.split_once('/').unwrap();
    let case = suite.index().case(&case.parse().unwrap()).unwrap();
    let check = case.checks.iter().find(|c| c.id.as_str() == check).unwrap();
    let profile = "owl2-rl".parse().unwrap();
    let reads = |media_type: &MediaType| reads.contains(&media_type.as_str());
    prepare(
        &suite,
        case,
        check,
        (&profile, None),
        reads,
        limit,
    )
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
    sink.judge(contradiction)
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
        Answer::Same
    );
    for wrong in [right, all + &fact("Cat", "sub", "Cat")] {
        let answer = judged("closure-1/closure", &wrong, false).await.answer;
        assert!(matches!(answer, Answer::Different(_)), "{answer}");
    }
}

#[tokio::test]
async fn the_suite_compares_what_was_read_when_it_can() {
    let right = fact("Tom", "likes", "Fish") + &fact("Tom", "likes", "Milk");
    for check in ["syntax-1/read", "syntax-1/write"] {
        assert_eq!(
            judged(check, &right, false).await.answer,
            Answer::Same
        );
        assert!(matches!(
            judged(check, "", false).await.answer,
            Answer::Different(_)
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
    let answer = sink.judge(false).answer;
    assert!(
        matches!(&answer, Answer::Error(e) if e.kind == ProductErrorKind::Limit),
        "{answer}"
    );
}
