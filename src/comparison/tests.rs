//! Tests of the comparison: each mistake in a report must be seen, and nothing
//! that doesn't count may matter.

use {
    super::*,
    crate::rdf::{
        ComparisonError,
        ComparisonLimit,
        Fact,
        FactReader,
        FactSet,
        FactSyntax,
    },
    std::fmt::Write as _,
};

mod input;
mod limits;
mod values;

const SH: &str = "http://www.w3.org/ns/shacl#";
const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const XSD: &str = "http://www.w3.org/2001/XMLSchema#";

/// `_:r type sh:ValidationReport` on each line, with an optional graph. `:x`
/// is an IRI, `'x` a text and `true` a boolean.
fn long(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        for term in line.split_whitespace() {
            let _ = match term {
                "type" | "first" | "rest" | "nil" => {
                    write!(out, "<{RDF}{term}> ")
                },
                "true" | "false" | "1" | "0" => {
                    write!(out, "\"{term}\"^^<{XSD}boolean> ")
                },
                _ if term.starts_with("rdf:") => {
                    write!(out, "<{RDF}{}> ", &term[4..])
                },
                _ if term.starts_with("sh:") => {
                    write!(out, "<{SH}{}> ", &term[3..])
                },
                _ if term.starts_with(':') => write!(out, "<urn:x{term}> "),
                _ if term.starts_with('\'') => {
                    write!(out, "\"{}\" ", &term[1..])
                },
                "DATA" => write!(out, "<urn:conformance:data> "),
                "SHAPES" => write!(out, "<urn:conformance:shapes> "),
                _ => write!(out, "{term} "),
            };
        }
        out.push_str(".\n");
    }
    out
}

async fn facts(text: &str) -> Vec<Fact> {
    let text = long(text);
    let mut reader = FactReader::new(text.as_bytes(), FactSyntax::NQuads);
    let mut facts = Vec::new();
    while let Some(fact) = reader.next().await.unwrap() {
        facts.push(fact);
    }
    facts
}

fn compare_with(
    limit: ComparisonLimit,
    kind: ResultKind,
    expected: &[Fact],
    given: &[Fact],
) -> Result<Verdict, ResultError> {
    let mut set = FactSet::new(limit);
    for fact in expected {
        set.insert(fact.clone())?;
    }
    let mut comparison = ResultComparison::new(kind, limit);
    comparison.expect(set)?;
    for fact in given {
        comparison.see(fact.clone())?;
    }
    comparison.compare()
}

async fn compare(
    kind: ResultKind,
    expected: &str,
    given: &str,
) -> Result<Verdict, ResultError> {
    compare_with(
        ComparisonLimit::default(),
        kind,
        &facts(expected).await,
        &facts(given).await,
    )
}

const SAME: Verdict = Verdict::Same { unchecked: None };

/// Whether the result is right, and its blank nodes too if that matters.
async fn is_same(kind: ResultKind, expected: &str, given: &str) -> bool {
    compare(kind, expected, given).await.unwrap() == SAME
}

/// Two results, one with a message. The second has a blank node as a shape, a
/// path of all kinds, and a value.
const REPORT: &str = "
    _:r type sh:ValidationReport
    _:r sh:conforms false
    _:r sh:result _:1
    _:1 type sh:ValidationResult
    _:1 sh:focusNode :a
    _:1 sh:resultPath :p
    _:1 sh:resultSeverity sh:Violation
    _:1 sh:sourceConstraintComponent sh:MinCountConstraintComponent
    _:1 sh:sourceShape :S
    _:1 sh:resultMessage 'missing
    _:r sh:result _:2
    _:2 sh:focusNode _:f
    _:2 sh:value 'one
    _:2 sh:resultSeverity sh:Warning
    _:2 sh:sourceConstraintComponent sh:SPARQLConstraintComponent
    _:2 sh:sourceConstraint _:c
    _:2 sh:sourceShape _:s
    _:2 sh:resultPath _:p
    _:p first :p
    _:p rest _:q
    _:q first _:i
    _:q rest nil
    _:i sh:inversePath _:m
    _:m sh:zeroOrMorePath :q
";

fn predicate(fact: &Fact) -> String {
    let predicate = fact.predicate.to_string();
    let name = predicate.trim_matches(['<', '>']);
    name.trim_start_matches(SH)
        .trim_start_matches(RDF)
        .to_owned()
}

#[tokio::test]
async fn every_single_mistake_is_seen() {
    let right = facts(REPORT).await;
    let other = facts(":other :p :other").await.remove(0).object;
    let limit = ComparisonLimit::default();
    let mut mistakes = 0;
    for at in 0..right.len() {
        // The type of a result is not compared.
        if right[at].to_string().contains("ValidationResult") {
            continue;
        }
        for drop in [true, false] {
            let mut wrong = right.clone();
            if drop {
                wrong.remove(at);
            } else {
                wrong[at].object = other.clone();
            }
            let result =
                compare_with(limit, ResultKind::Report, &right, &wrong);
            assert!(
                !matches!(result, Ok(Verdict::Same { .. })),
                "not seen: drop {drop}, {}",
                predicate(&right[at])
            );
            mistakes += 1;
        }
    }
    assert_eq!(mistakes, 2 * (right.len() - 1));
}

#[tokio::test]
async fn more_mistakes_are_seen() {
    let wrong = |from: &str, to: &str| {
        assert!(REPORT.contains(from), "{from}");
        REPORT.replace(from, to)
    };
    for (what, given) in [
        (
            "conforms the other way",
            wrong("conforms false", "conforms true"),
        ),
        ("a result twice", {
            let about = |line: &&str| line.contains("_:1");
            let lines: Vec<_> = REPORT.lines().filter(about).collect();
            REPORT.to_owned() + &lines.join("\n").replace("_:1", "_:3")
        }),
        ("another severity", wrong("sh:Warning", "sh:Info")),
        (
            "another step",
            wrong("sh:zeroOrMorePath", "sh:oneOrMorePath"),
        ),
        (
            "another end of the path",
            wrong("Path :q", "Path :p"),
        ),
        ("a path in another order", {
            wrong("_:p first :p", "_:p first _:i")
                .replace("_:q first _:i", "_:q first :p")
        }),
        ("a longer path", {
            wrong(
                "_:q rest nil",
                "_:q rest _:l\n_:l first :p\n_:l rest nil",
            )
        }),
        (
            "one shape for both",
            wrong("sourceShape :S", "sourceShape _:s"),
        ),
        (
            "the focus node as value",
            wrong("value 'one", "value _:f"),
        ),
        (
            "another text as value",
            wrong("value 'one", "value 'two"),
        ),
        (
            "one more value",
            wrong("value 'one", "value 'one\n_:2 sh:value 'x"),
        ),
    ] {
        let verdict = compare(ResultKind::Report, REPORT, &given).await;
        assert!(
            matches!(verdict, Ok(Verdict::Different(_))),
            "{what}: {verdict:?}"
        );
    }
}

#[tokio::test]
async fn what_does_not_count_does_not_matter() {
    let kind = ResultKind::Report;
    assert!(is_same(kind, REPORT, REPORT).await);
    // Other labels, another spelling of the boolean, more facts, messages that
    // nobody expects, and details with results of their own.
    let given = REPORT
        .replace("_:f", "_:p9")
        .replace("_:1", "_:f")
        .replace("_:r", "<urn:my-report>")
        .replace("false", "0") +
        "_:2 sh:resultMessage 'my-own
         _:2 sh:detail _:d
         _:d sh:focusNode :b
         :a :b :c
         <urn:my-report> sh:conformanceDisallows sh:Info
         _:i type :Path";
    assert!(is_same(kind, REPORT, &given).await);
}

#[tokio::test]
async fn expected_severities_of_conformance_count() {
    let expected = "_:r type sh:ValidationReport
        _:r sh:conforms true
        _:r sh:conformanceDisallows sh:Info";
    assert!(is_same(ResultKind::Report, expected, expected).await);
    for other in ["", "_:r sh:conformanceDisallows sh:Warning"] {
        let given =
            expected.replace("_:r sh:conformanceDisallows sh:Info", other);
        assert!(!is_same(ResultKind::Report, expected, &given).await);
    }
}

#[tokio::test]
async fn a_report_that_is_none_is_an_error() {
    let with = |from: &str, to: &str| REPORT.replace(from, to);
    let more = |more: &str| format!("{REPORT}{more}");
    for (given, part) in [
        (String::new(), "0 nodes"),
        (
            with("type sh:ValidationReport", "type :Report"),
            "0 nodes",
        ),
        (more("_:z type sh:ValidationReport"), "2 nodes"),
        (
            with("_:r sh:conforms false", ""),
            "one sh:conforms",
        ),
        (more("_:r sh:conforms true"), "one sh:conforms"),
        (
            with("conforms false", "conforms 'false"),
            "one sh:conforms",
        ),
        (more("_:r sh:result 'x"), "can't be a result"),
        (with("resultPath :p", "resultPath 'p"), "no path"),
        (
            with("resultPath :p", "resultPath _:unknown"),
            "no path",
        ),
        (
            with("zeroOrMorePath :q", "zeroOrMorePath _:i"),
            "itself",
        ),
        (
            with("zeroOrMorePath :q", "zeroOrMorePath _:p"),
            "itself",
        ),
        (with("_:q rest nil", "_:q rest _:p"), "itself"),
        (with("_:q rest nil", "_:q rest :other"), "no path"),
        (more("_:q rest _:p"), "no path"),
        (more("_:p first :x"), "no path"),
        (more("_:i sh:zeroOrOnePath :x"), "no path"),
        (more("_:p sh:inversePath :x"), "no path"),
    ] {
        let error = compare(ResultKind::Report, REPORT, &given)
            .await
            .unwrap_err();
        assert!(
            error.to_string().contains(part),
            "{error}\n{given}"
        );
        assert!(!error.is_limit());
    }
}

#[tokio::test]
async fn a_new_fact_belongs_to_its_graph() {
    let expected = ":a :p :b\n :a :p :c :g";
    assert!(is_same(ResultKind::Facts, expected, expected).await);
    for wrong in [
        // In the default graph, in another graph, or in both.
        ":a :p :b\n :a :p :c",
        ":a :p :b\n :a :p :c :h",
        ":a :p :b\n :a :p :c :g\n :a :p :c",
        ":a :p :b :g\n :a :p :c :g",
    ] {
        assert!(
            !is_same(ResultKind::Facts, expected, wrong).await,
            "{wrong}"
        );
    }
}
