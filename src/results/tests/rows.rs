//! What counts in rows.

use {super::*, crate::index::ColumnName};

fn rules(ordered: bool, reduced: bool, calculated: &[&str]) -> RowRules {
    let calculated: Vec<ColumnName> = calculated
        .iter()
        .map(|name| name.parse().unwrap())
        .collect();
    RowRules { ordered, reduced, calculated }
}

fn is_same(verdict: &RowVerdict) -> bool {
    matches!(verdict, RowVerdict::Same { .. })
}

#[test]
fn how_often_a_row_is_there_counts() {
    let one = rows("x", &[&["<urn:a>"], &["<urn:b>"]]);
    let two = rows("x", &[&["<urn:b>"], &["<urn:a>"], &["<urn:a>"]]);
    let plain = RowRules::default();
    let RowVerdict::Different(how) = one.compare(&two, &plain, LIMIT) else {
        panic!()
    };
    assert_eq!(
        how,
        "0 rows missing\n1 rows extra\n  ?x = <urn:a>"
    );
    // REDUCED: at least once, and never more often.
    let reduced = rules(false, true, &[]);
    assert_eq!(two.compare(&one, &reduced, LIMIT), SAME);
    assert!(!is_same(&one.compare(&two, &reduced, LIMIT)));
    let less = rows("x", &[&["<urn:a>"]]);
    assert!(!is_same(&two.compare(&less, &reduced, LIMIT)));
}

#[test]
fn no_value_is_not_an_empty_text() {
    let none = rows("x", &[&[""]]);
    let empty = rows("x", &[&["\"\""]]);
    assert!(!is_same(&same(&none, &empty)));
    assert!(!is_same(&same(&none, &rows("x", &[]))));
    assert!(is_same(&same(
        &rows("", &[&[]]),
        &rows("", &[&[]])
    )));
}

#[test]
fn blank_nodes_have_one_mapping_for_the_whole_result() {
    let left = rows("x y", &[&["_:a", "<urn:1>"], &["_:a", "<urn:2>"]]);
    let right = rows("x y", &[&["_:b", "<urn:2>"], &["_:b", "<urn:1>"]]);
    let apart = rows("x y", &[&["_:b", "<urn:2>"], &["_:c", "<urn:1>"]]);
    assert_eq!(same(&left, &right), SAME);
    assert!(!is_same(&same(&left, &apart)));
    let twice = rows("x", &[&["_:a"], &["_:a"], &["_:b"]]);
    let other = rows("x", &[&["_:c"], &["_:d"], &["_:d"]]);
    assert_eq!(same(&twice, &other), SAME);
    let three = rows("x", &[&["_:c"], &["_:d"], &["_:e"]]);
    assert!(!is_same(&same(&twice, &three)));
    // Inside a triple too.
    let triple = |name: &str| format!("<<( _:{name} <urn:p> <urn:o> )>>");
    let left = rows("x y", &[&[&triple("a"), "_:a"]]);
    // `term` reads the label in a triple as N-Triples does.
    assert!(!is_same(&same(
        &left,
        &rows("x y", &[&["_:a", "_:a"]])
    )));
}

#[test]
fn rows_with_the_same_number_may_change_places() {
    let mut expected = ResultSet::new(["x".to_owned()], LIMIT).unwrap();
    for (value, place) in [("<urn:a>", 1), ("<urn:b>", 1), ("<urn:c>", 2)] {
        let cell = ("x".to_owned(), term(value));
        expected.add([cell], Some(place)).unwrap();
    }
    let ordered = rules(true, false, &[]);
    for (given, right) in [
        (["<urn:a>", "<urn:b>", "<urn:c>"], true),
        (["<urn:b>", "<urn:a>", "<urn:c>"], true),
        (["<urn:a>", "<urn:c>", "<urn:b>"], false),
    ] {
        let cells: Vec<[&str; 1]> = given.map(|cell| [cell]).to_vec();
        let cells: Vec<&[&str]> = cells.iter().map(|c| &c[..]).collect();
        let given = rows("x", &cells);
        let verdict = expected.compare(&given, &ordered, LIMIT);
        assert_eq!(is_same(&verdict), right, "{verdict:?}");
        if let RowVerdict::Different(how) = verdict {
            assert!(
                how.starts_with("the rows have another order"),
                "{how}"
            );
        }
        assert_eq!(same(&expected, &given), SAME);
    }
}

const NUMBERS: &[(&str, &str, &str, bool)] = &[
    ("decimal", "2.0", "+02.00", true),
    ("decimal", "2", "2.0", true),
    ("decimal", "-0.0", "0", true),
    ("decimal", "2.0", "2.01", false),
    ("decimal", "1e0", "1", false),
    ("integer", "007", "7", true),
    (
        "integer",
        "123456789012345678901234567890",
        "0123456789012345678901234567890",
        true,
    ),
    (
        "integer",
        "123456789012345678901234567890",
        "123456789012345678901234567891",
        false,
    ),
    ("integer", "7.0", "7", false),
    ("double", "1.0E0", "1", true),
    ("double", "INF", "+INF", true),
    ("double", "inf", "INF", false),
    ("double", "0", "-0", false),
    ("double", "0.1", "0.10000000000000001", true),
    ("float", "0.1", "0.100000001", true),
    ("float", "0.1", "0.2", false),
    ("boolean", "1", "true", true),
    ("boolean", "0", "true", false),
    (
        "dateTime",
        "2020-01-01T00:00:00.500Z",
        "2020-01-01T00:00:00.5+00:00",
        true,
    ),
    (
        "dateTime",
        "2020-01-01T00:00:00Z",
        "2020-01-01T00:00:00.0Z",
        true,
    ),
    (
        "dateTime",
        "2020-01-01T00:00:00Z",
        "2020-01-01T00:00:00",
        false,
    ),
    (
        "dateTime",
        "2020-01-01T01:00:00+01:00",
        "2020-01-01T00:00:00Z",
        false,
    ),
    ("date", "2020-01-10", "2020-01-1", false),
    ("dayTimeDuration", "PT0S", "-P0D", true),
    ("dayTimeDuration", "P1D", "PT24H", true),
    ("dayTimeDuration", "PT1.50S", "PT1.5S", true),
    ("yearMonthDuration", "P1Y", "P12M", true),
    ("duration", "P1M", "P30D", false),
    ("duration", "P", "PT", false),
    ("other", "1", "01", false),
];

#[test]
fn only_a_calculated_column_may_have_another_spelling() {
    for &(datatype, first, second, equal) in NUMBERS {
        let term = |text: &str| {
            format!("\"{text}\"^^<http://www.w3.org/2001/XMLSchema#{datatype}>")
        };
        let [left, right] =
            [first, second].map(|text| rows("x", &[&[&term(text)]]));
        let calculated = rules(false, false, &["x"]);
        let verdict = left.compare(&right, &calculated, LIMIT);
        let spelled = RowVerdict::Same { other_spelling: true };
        assert_eq!(
            verdict == spelled,
            equal,
            "{first} {second} {datatype}"
        );
        assert!(!is_same(&same(&left, &right)));
        assert_eq!(left.compare(&left, &calculated, LIMIT), SAME);
    }
    // Another datatype is another value.
    let left = rows("x", &[&[
        "\"1\"^^<http://www.w3.org/2001/XMLSchema#integer>",
    ]]);
    let right = rows("x", &[&[
        "\"1\"^^<http://www.w3.org/2001/XMLSchema#decimal>",
    ]]);
    assert!(!is_same(&left.compare(
        &right,
        &rules(false, false, &["x"]),
        LIMIT
    )));
}

/// Two rings of blank nodes against one of twice the size: every node looks
/// the same, so only a search can tell.
#[test]
fn a_search_that_takes_too_long_decides_nothing() {
    let ring = |ends: &[u32]| {
        let mut set = ResultSet::new(["x".into(), "y".into()], LIMIT).unwrap();
        let mut start = 0;
        for end in ends {
            for node in start..*end {
                let next = if node + 1 == *end { start } else { node + 1 };
                let cells = [("x", node), ("y", next)];
                let cells =
                    cells.map(|(c, n)| (c.to_owned(), blank(&n.to_string())));
                set.add(cells, None).unwrap();
            }
            start = *end;
        }
        set
    };
    let (one, two) = (ring(&[40]), ring(&[20, 40]));
    assert!(matches!(
        same(&one, &two),
        RowVerdict::Different(_)
    ));
    let few = ComparisonLimit { steps: 50, ..LIMIT };
    let verdict = one.compare(&two, &RowRules::default(), few);
    assert!(
        matches!(verdict, RowVerdict::NotDecided(_)),
        "{verdict:?}"
    );
}

#[test]
fn a_reduced_result_with_unlike_numbers_of_blank_rows_is_not_decided() {
    let expected = rows("x", &[&["_:a"], &["_:a"], &["_:b"]]);
    let reduced = rules(false, true, &[]);
    let judge = |cells: &[&[&str]]| {
        expected.compare(&rows("x", cells), &reduced, LIMIT)
    };
    assert_eq!(judge(&[&["_:c"], &["_:d"]]), SAME);
    assert_eq!(judge(&[&["_:c"], &["_:c"], &["_:d"]]), SAME);
    assert!(matches!(
        judge(&[&["_:c"], &["_:c"], &["_:d"], &["_:d"]]),
        RowVerdict::NotDecided(_)
    ));
    let thrice = [&["_:c"][..], &["_:c"], &["_:c"], &["_:d"]];
    assert!(matches!(judge(&thrice), RowVerdict::Different(_)));
}

#[test]
fn a_message_names_a_few_rows() {
    let many: Vec<String> = (0..30).map(|n| format!("<urn:{n}>")).collect();
    let cells: Vec<[&str; 1]> = many.iter().map(|m| [m.as_str()]).collect();
    let cells: Vec<&[&str]> = cells.iter().map(|c| &c[..]).collect();
    let RowVerdict::Different(how) = same(&rows("x", &cells), &rows("x", &[]))
    else {
        panic!()
    };
    assert!(how.contains("30 rows missing"), "{how}");
    assert!(how.contains("and 20 more"), "{how}");
}

#[test]
fn facts_and_rows_say_the_same() {
    use {
        super::super::{head_facts, row_facts},
        crate::rdf::FactSet,
    };
    let mut facts = FactSet::new(LIMIT);
    let all = head_facts(["x", "y"])
        .into_iter()
        .chain(row_facts(1, [
            ("x", string("a")),
            ("y", blank("n")),
        ]))
        .chain(row_facts(2, [("x", blank("n"))]));
    for fact in all {
        facts.insert(fact).unwrap();
    }
    let result = QueryResult::from_facts(&facts, LIMIT).unwrap();
    let QueryResult::Rows(given) = result else {
        panic!()
    };
    assert!(given.is_numbered());
    let expected = rows("x y", &[&["\"a\"", "_:b"], &["_:b", ""]]);
    let ordered = rules(true, false, &[]);
    assert_eq!(expected.compare(&given, &ordered, LIMIT), SAME);
    let empty = FactSet::new(LIMIT);
    assert!(QueryResult::from_facts(&empty, LIMIT).is_err());
}
