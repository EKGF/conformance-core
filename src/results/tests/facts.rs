//! Results that are written as facts.

use {
    super::*,
    crate::{
        rdf::{FactReader, FactSet, FactSyntax},
        results::{head_facts, row_facts},
    },
};

#[test]
fn facts_and_rows_say_the_same() {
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
    let ordered = RowRules { ordered: true, ..RowRules::default() };
    assert_eq!(expected.compare(&given, &ordered, LIMIT), SAME);
    let empty = FactSet::new(LIMIT);
    assert!(QueryResult::from_facts(&empty, LIMIT).is_err());
}

/// Reads lines whose words `rs:x` belong to the vocabulary of results.
async fn result(lines: &str) -> Result<QueryResult, FormatError> {
    let text: String = lines
        .split(' ')
        .map(|part| {
            let word = match part {
                "a" => {
                    "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>".into()
                },
                part => {
                    part.strip_prefix("rs:").map_or_else(
                        || part.to_owned(),
                        |word| {
                            format!(
                            "<http://www.w3.org/2001/sw/DataAccess/tests/\
                             result-set#{word}>"
                        )
                        },
                    )
                },
            };
            word.replace(
                "^int",
                "^^<http://www.w3.org/2001/XMLSchema#integer>",
            )
            .replace(
                "^bool",
                "^^<http://www.w3.org/2001/XMLSchema#boolean>",
            ) + " "
        })
        .collect();
    let mut reader = FactReader::new(text.as_bytes(), FactSyntax::NQuads);
    let mut facts = FactSet::new(LIMIT);
    while let Some(fact) = reader.next().await.unwrap() {
        facts.insert(fact).unwrap();
    }
    QueryResult::from_facts(&facts, LIMIT)
}

const GOOD: &str = "_:r a rs:ResultSet .
_:r rs:resultVariable \"x\" .
_:r rs:solution _:1 .
_:1 rs:index \"1\"^int .
_:1 rs:binding _:c .
_:c rs:variable \"x\" .
_:c rs:value <urn:a> .
";

#[tokio::test]
async fn every_fact_has_its_place_in_the_result() {
    let expected = rows("x", &[&["<urn:a>"]]);
    let Ok(QueryResult::Rows(given)) = result(GOOD).await else {
        panic!()
    };
    assert_eq!(same(&expected, &given), SAME);
    let empty_row = format!("{GOOD}_:r rs:solution _:2 .\n");
    let Ok(QueryResult::Rows(given)) = result(&empty_row).await else {
        panic!()
    };
    let expected = rows("x", &[&["<urn:a>"], &[""]]);
    assert_eq!(same(&expected, &given), SAME);
    for (more, why) in [
        // A row that hangs nowhere.
        ("_:2 rs:index \"2\"^int .", "belong to no row"),
        ("_:2 rs:binding _:d .", "belong to no row"),
        ("_:d rs:variable \"x\" .", "belong to no row"),
        // Another word, or a word in another place.
        ("_:r rs:other _:2 .", "rs:other"),
        ("_:1 rs:solution _:2 .", "rs:solution"),
        ("_:1 rs:value <urn:b> .", "rs:value"),
        ("_:c rs:index \"1\"^int .", "rs:index"),
        ("_:1 a rs:ResultSet .", "not 2"),
        ("_:1 a rs:Row .", "rs:type"),
        ("_:r a rs:Row .", "one rs:type"),
        ("_:r <urn:p> _:2 .", "no place"),
        ("_:r rs:solution _:2 <urn:g> .", "no place"),
        // One cell in two rows.
        (
            "_:r rs:solution _:2 .\n_:2 rs:binding _:c .",
            "one rs:variable, not 0",
        ),
        ("_:s a rs:ResultSet .", "not 2"),
        (
            "_:r rs:boolean \"true\"^bool .",
            "no rows beside it",
        ),
        ("_:1 rs:index \"2\"^int .", "one rs:index, not 2"),
        ("_:c rs:value <urn:b> .", "one rs:value, not 2"),
        (
            "_:r rs:solution _:2 .\n_:2 rs:index \"a\"^int .",
            "no number",
        ),
        (
            "_:r rs:solution _:2 .\n_:2 rs:index \"2\" .",
            "no number",
        ),
    ] {
        match result(&format!("{GOOD}{more}\n")).await {
            Err(FormatError::Wrong(how)) => {
                assert!(how.contains(why), "{more}: {how}");
            },
            other => panic!("{more}: {other:?}"),
        }
    }
}

#[tokio::test]
async fn yes_or_no_stands_alone() {
    let yes = "_:r a rs:ResultSet .\n_:r rs:boolean \"true\"^bool .\n";
    assert_eq!(result(yes).await, Ok(QueryResult::Boolean(true)));
    for more in [
        "_:r rs:resultVariable \"x\" .",
        "_:r rs:solution _:1 .",
        "_:1 rs:index \"1\"^int .",
        "_:r rs:boolean \"false\"^bool .",
    ] {
        let given = result(&format!("{yes}{more}\n")).await;
        assert!(given.is_err(), "{more}: {given:?}");
    }
}

#[tokio::test]
async fn each_row_of_a_product_has_a_number_of_its_own() {
    let second = |place: &str| {
        format!("{GOOD}_:r rs:solution _:2 .\n_:2 rs:index {place}^int .\n")
    };
    for (text, good) in [
        (GOOD.to_owned(), true),
        (second("\"2\""), true),
        (second("\"7\""), true),
        (second("\"1\""), false),
        (format!("{GOOD}_:r rs:solution _:2 .\n"), false),
    ] {
        let Ok(QueryResult::Rows(given)) = result(&text).await else {
            panic!("{text}")
        };
        assert_eq!(given.is_numbered(), good, "{text}");
    }
}
