//! What counts in rows.

use super::*;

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
    // A row too many is certain, and so is a row without a blank node.
    let mut more = ring(&[20, 40]);
    let twice = [("x", blank("0")), ("y", blank("1"))];
    more.add(twice.map(|(c, t)| (c.to_owned(), t)), None)
        .unwrap();
    let mut other = ring(&[20, 39]);
    let ground = [("x", term("<urn:a>")), ("y", blank("1"))];
    other
        .add(ground.map(|(c, t)| (c.to_owned(), t)), None)
        .unwrap();
    for given in [&more, &other] {
        for reduced in [false, true] {
            let rules = rules(false, reduced, &["x"]);
            let verdict = one.compare(given, &rules, few);
            if reduced && std::ptr::eq(given, &raw const more) {
                assert!(!is_same(&verdict), "{verdict:?}");
            } else {
                assert!(
                    matches!(verdict, RowVerdict::Different(_)),
                    "{verdict:?}"
                );
            }
        }
    }
}

/// The order is wrong whatever the blank nodes are, and the search for a better
/// message doesn't change that.
#[test]
fn a_wrong_order_is_certain() {
    let ring = (0..40).map(|n| [n, (n + 1) % 40]);
    let cells: Vec<[String; 3]> = ring
        .map(|[a, b]| [format!("_:{a}"), format!("_:{b}"), String::new()])
        .chain([["<urn:a>"; 3].map(str::to_owned)])
        .collect();
    let rows_of = |cells: &[[String; 3]]| {
        let cells: Vec<Vec<&str>> = cells
            .iter()
            .map(|row| row.iter().map(String::as_str).collect())
            .collect();
        let cells: Vec<&[&str]> = cells.iter().map(Vec::as_slice).collect();
        rows("x y z", &cells)
    };
    let mut other = cells.clone();
    other.swap(0, 40);
    let few = ComparisonLimit { steps: 50, ..LIMIT };
    let verdict = rows_of(&cells).compare(
        &rows_of(&other),
        &rules(true, false, &[]),
        few,
    );
    let RowVerdict::Different(how) = verdict else {
        panic!("{verdict:?}")
    };
    // Nobody knows whether only the order is wrong.
    assert!(!how.contains("order"), "{how}");
}

/// The labels of a product never meet those that the judge makes.
#[test]
fn any_label_is_possible() {
    let set = |label: &str, other: &str| {
        let mut set =
            ResultSet::new(["x".to_owned(), "y".to_owned()], LIMIT).unwrap();
        for (x, y) in [(label, other), (other, other)] {
            let cells = [("x", blank(x)), ("y", blank(y))];
            set.add(cells.map(|(c, t)| (c.to_owned(), t)), None)
                .unwrap();
        }
        set
    };
    let expected = set("a", "b");
    for label in ["row/0", "row/1", "!row/0", "#row/0", "1/a", ""] {
        assert_eq!(same(&expected, &set(label, "z")), SAME, "{label}");
        assert_eq!(same(&expected, &set("z", label)), SAME, "{label}");
    }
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
