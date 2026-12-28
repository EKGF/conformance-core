//! CSV and TSV.

use super::{
    formats::{URI, refused},
    *,
};

/// CSV and TSV have an order of columns in their first line. Only the names
/// count.
#[test]
fn the_columns_of_csv_and_tsv_go_by_their_name() {
    for (format, text) in [
        (ResultFormat::Csv, "b,a\r\n1,2\r\n"),
        (ResultFormat::Tsv, "?b\t?a\n\"1\"\t\"2\"\n"),
    ] {
        assert_reads(format, text, &rows("a b", &[&["\"2\"", "\"1\""]]));
        let QueryResult::Rows(given) = read(format, text).unwrap() else {
            panic!()
        };
        for (expected, why) in [
            (
                rows("a b", &[&["\"1\"", "\"2\""]]),
                "1 rows missing",
            ),
            (
                rows("a b c", &[&["\"2\"", "\"1\"", ""]]),
                "missing columns: ?c",
            ),
            (rows("a", &[&["\"2\""]]), "extra columns: ?b"),
        ] {
            let RowVerdict::Different(how) = same(&expected, &given) else {
                panic!("{why}")
            };
            assert!(how.contains(why), "{how}");
        }
    }
}

#[test]
fn csv_has_texts_and_blank_nodes() {
    let text = "x,\"y\"\n\"a,\"\"b\"\"\r\nc\",\r\n_:n,urn:a\n";
    let expected = rows("x y", &[&["\"a,\\\"b\\\"\\r\\nc\"", "\"\""], &[
        "_:b",
        "\"urn:a\"",
    ]]);
    assert_reads(ResultFormat::Csv, text, &expected);
    // No columns, one column, and no line end at the end.
    assert_reads(
        ResultFormat::Csv,
        "\n\n\n",
        &rows("", &[&[], &[]]),
    );
    assert_reads(
        ResultFormat::Csv,
        "x\n\n1",
        &rows("x", &[&["\"\""], &["\"1\""]]),
    );
    // The quotes inside a triple are doubled once more in the field.
    let triple = "x\r\n\"<<( _:c urn:b \"\"a \"\"\"\"b\"\"\"\"\"\" )>>\"\r\n";
    let QueryResult::Rows(given) = read(ResultFormat::Csv, triple).unwrap()
    else {
        panic!()
    };
    let expected = rows("x", &[&["<<( _:z <urn:b> \"a \\\"b\\\"\" )>>"]]);
    assert_eq!(same(&expected, &given), SAME);
    for (text, why) in [
        ("", "a first line"),
        ("x,x\n", "twice"),
        ("x\n1,2\n", "line 2: 2 fields and not 1"),
        ("x\na\"b\n", "must be in quotes"),
        ("x\n\"a\n", "is missing at the end"),
        ("x\n\"a\"b\n", "there must be a ','"),
        ("x\ra\r", "there must be a ','"),
    ] {
        refused(ResultFormat::Csv, text, why);
    }
}

#[test]
fn tsv_has_terms_in_turtle() {
    let xsd = |text: &str, datatype: &str| {
        format!("\"{text}\"^^<http://www.w3.org/2001/XMLSchema#{datatype}>")
    };
    for (cell, expected) in [
        ("<urn:a>", URI.to_owned()),
        ("_:x.1", "_:b".to_owned()),
        (
            "'a \"b\" \\'c\\''",
            "\"a \\\"b\\\" 'c'\"".to_owned(),
        ),
        ("\"a\\tb\"@en", "\"a\\tb\"@en".to_owned()),
        ("'a'@en--rtl", "\"a\"@en--rtl".to_owned()),
        ("-1", xsd("-1", "integer")),
        ("+.5", xsd("+.5", "decimal")),
        ("1.e0", xsd("1.e0", "double")),
        ("true", xsd("true", "boolean")),
        (
            "<<( <urn:a> <urn:b> 1 )>>",
            format!("<<( <urn:a> <urn:b> {} )>>", xsd("1", "integer")),
        ),
        ("", String::new()),
    ] {
        let text = format!("?x\t?y\n{cell}\t<urn:a>\r\n");
        let expected = rows("x y", &[&[&expected, URI]]);
        assert_reads(ResultFormat::Tsv, &text, &expected);
    }
    assert_reads(ResultFormat::Tsv, "\n\n", &rows("", &[&[]]));
    assert_reads(ResultFormat::Tsv, "?x\n\n1\n", &{
        rows("x", &[&[""], &[&xsd("1", "integer")]])
    });
    for (text, why) in [
        ("", "a first line"),
        ("x\n", "no variable"),
        ("?x\t\n", "no variable"),
        ("?x\n1\t2\n", "line 2: 2 fields and not 1"),
        ("?x\t?y\n\n", "0 fields and not 2"),
        ("?x\nabc\n", "\"abc\" is no term"),
        ("?x\n1.\n", "\"1.\" is no term"),
        ("?x\n.e1\n", "\".e1\" is no term"),
        ("?x\nxsd:a\n", "no term"),
        ("?x\n'a\n", "no end"),
        ("?x\n<urn:a> <urn:b>\n", "the end of the term"),
        ("?x\n'''a'''\n", "in \"'''a'''\""),
    ] {
        refused(ResultFormat::Tsv, text, why);
    }
}

#[test]
fn a_result_has_limits() {
    let small = ComparisonLimit { steps: 10, facts: 3 };
    for (format, text) in [
        (ResultFormat::Csv, "a,b\n1,2\n1,2\n"),
        (ResultFormat::Csv, "\n\n\n\n\n"),
        (ResultFormat::Tsv, "?a\t?b\n1\t2\n1\t2\n"),
    ] {
        assert_eq!(
            format.read(text.as_bytes(), small),
            Err(FormatError::Limit(
                crate::rdf::ComparisonError::Facts { limit: 3 }
            ))
        );
    }
    assert!(ResultFormat::Csv.read(b"a\n\xff\n", LIMIT).is_err());
}
