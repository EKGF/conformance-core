//! Lists of nodes that are compared by value and datatype.

use super::*;

/// `'4 integer` is `"4"^^xsd:integer`, and the other terms are written out.
async fn list(nodes: &[&str]) -> Vec<Fact> {
    let mut text = String::new();
    for (place, node) in (1..).zip(nodes) {
        let node = node.strip_prefix('\'').map_or_else(
            || (*node).to_owned(),
            |value| {
                let (value, datatype) = value.rsplit_once(' ').unwrap();
                format!("\"{value}\"^^<{XSD}{datatype}>")
            },
        );
        let _ = writeln!(text, "_:l <{RDF}_{place}> {node} .");
    }
    let mut reader = FactReader::new(text.as_bytes(), FactSyntax::NQuads);
    let mut facts = Vec::new();
    while let Some(fact) = reader.next().await.unwrap() {
        facts.push(fact);
    }
    facts
}

async fn verdict(
    expected: &[&str],
    given: &[&str],
    ordered: bool,
    by_value: bool,
) -> Verdict {
    compare_with(
        ComparisonLimit::default(),
        ResultKind::Nodes { ordered, by_value },
        &list(expected).await,
        &list(given).await,
    )
    .unwrap()
}

/// Pairs with the same datatype, and whether their values are the same.
const PAIRS: &[(&str, &str, bool)] = &[
    ("'4 decimal", "'4.0 decimal", true),
    ("'4 decimal", "'+04.00 decimal", true),
    ("'4 decimal", "'5 decimal", false),
    ("'0 integer", "'00 integer", true),
    ("'0 integer", "'-0 integer", true),
    ("'4 integer", "'4.0 decimal", false),
    ("'4 integer", "'4 int", false),
    ("'4 float", "'4 double", false),
    ("'1.0 double", "'1.0E0 double", true),
    ("'NaN double", "'NaN double", true),
    ("'0 double", "'-0 double", false),
    ("'0.1 float", "'0.10000000149 float", true),
    ("'0.1 double", "'0.10000000149 double", false),
    ("'1 boolean", "'true boolean", true),
    ("'1 boolean", "'false boolean", false),
    ("'2.5E0 double", "'25E-1 double", true),
    (
        "'2026-01-01T12:00:00Z dateTime",
        "'2026-01-01T12:00:00.0+00:00 dateTime",
        true,
    ),
    (
        "'2026-01-01T12:00:00Z dateTime",
        "'2026-01-01T13:00:00+01:00 dateTime",
        false,
    ),
    (
        "'2026-01-01Z date",
        "'2026-01-01+00:00 date",
        true,
    ),
    ("'2026-01-01Z date", "'2026-01-01 date", false),
    ("'10:00:00 time", "'10:00:00.00 time", true),
    ("'2026Z gYear", "'2026+00:00 gYear", true),
    ("'PT60S duration", "'PT1M duration", true),
    (
        "'P12M yearMonthDuration",
        "'P1Y yearMonthDuration",
        true,
    ),
    ("'P30D duration", "'P1M duration", false),
    ("'0a hexBinary", "'0A hexBinary", true),
    ("'YQ== base64Binary", "'YQ= = base64Binary", true),
    // A text that is no value of its datatype equals only itself.
    ("'x integer", "'x integer", true),
    ("'x integer", "'X integer", false),
    ("'1.0 integer", "'1 integer", false),
    ("' 4 integer", "'4 integer", false),
    ("'300 byte", "'0300 byte", false),
    // Texts, addresses and unknown datatypes have no other spelling.
    ("'4 string", "'4.0 string", false),
    ("'A anyURI", "'a anyURI", false),
    ("'4 unknown", "'4.0 unknown", false),
    ("\"a\"@en", "\"a\"@EN", true),
    ("\"a\"@en", "\"a\"@en-US", false),
    ("\"4\"@en", "\"4.0\"@en", false),
    ("<urn:4>", "<urn:4.0>", false),
];

#[tokio::test]
async fn only_the_same_value_and_datatype_is_the_same() {
    for &(one, other, right) in PAIRS {
        for (expected, given) in [(one, other), (other, one)] {
            for ordered in [true, false] {
                let verdict =
                    verdict(&[expected], &[given], ordered, true).await;
                assert_eq!(
                    verdict == SAME,
                    right,
                    "{expected} / {given}: {verdict:?}"
                );
            }
        }
    }
}

#[tokio::test]
async fn the_text_counts_unless_the_check_says_otherwise() {
    for &(one, other, _) in PAIRS {
        // Capitals in a language tag never count.
        let right = one.to_lowercase() == other.to_lowercase() &&
            (one == other || one.contains('@'));
        let verdict = verdict(&[one], &[other], true, false).await;
        assert_eq!(verdict == SAME, right, "{one} / {other}");
    }
}

#[tokio::test]
async fn how_often_and_the_order_still_count() {
    let expected = ["'1 integer", "'01 integer", "'2 integer"];
    let twice = ["'+1 integer", "'001 integer", "'02 integer"];
    let other = ["'02 integer", "'1 integer", "'1 integer"];
    let few = ["'1 integer", "'2 integer"];
    let wrong = ["'1 integer", "'2 integer", "'02 integer"];
    for (given, in_order, any_order) in [
        (&twice[..], true, true),
        (&other, false, true),
        (&few, false, false),
        (&wrong, false, false),
    ] {
        for (ordered, right) in [(true, in_order), (false, any_order)] {
            let verdict = verdict(&expected, given, ordered, true).await;
            assert_eq!(verdict == SAME, right, "{given:?} {ordered}");
        }
    }
}

#[tokio::test]
async fn a_value_inside_a_triple_is_compared_too() {
    let triple = |value: &str, datatype: &str| {
        format!("<<( _:b <urn:p> \"{value}\"^^<{XSD}{datatype}> )>>")
    };
    let expected = triple("4", "decimal");
    for (given, right) in [
        (triple("4.0", "decimal"), true),
        (triple("4", "integer"), false),
        (triple("5", "decimal"), false),
    ] {
        let verdict = verdict(&[&expected], &[&given], true, true).await;
        assert_eq!(verdict == SAME, right, "{given}");
    }
}

#[tokio::test]
async fn a_difference_shows_the_text_of_the_product() {
    let verdict =
        verdict(&["'4 decimal"], &["'5.00 decimal"], true, true).await;
    let Verdict::Different(how) = verdict else {
        panic!("5 is not 4")
    };
    assert!(how.contains("5.00"), "{how}");
}
