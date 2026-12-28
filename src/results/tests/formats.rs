//! Each format, with what its standard allows and what it doesn't.

use super::*;

const URI: &str = "<urn:a>";
const JSON: &str = r#"{"head": {"vars": ["x", "y"], "link": ["m"]},
 "results": {"bindings": [ROWS]}}"#;
const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<sparql xmlns="http://www.w3.org/2005/sparql-results#"
        xmlns:its="http://www.w3.org/2005/11/its" its:version="2.0">
  <head><variable name="x"/><variable name="y"/><link href="m"/></head>
  <!-- rows --><results>ROWS</results>
</sparql>
"#;

fn json(rows: &str) -> String { JSON.replace("ROWS", rows) }

fn xml(rows: &str) -> String { XML.replace("ROWS", rows) }

/// Each kind of term: as N-Triples, JSON and XML write it.
const TERMS: &[(&str, &str, &str)] = &[
    (
        URI,
        r#"{"type": "uri", "value": "urn:a"}"#,
        "<uri>urn:a</uri>",
    ),
    (
        "_:b",
        r#"{"type": "bnode", "value": "other"}"#,
        "<bnode>other</bnode>",
    ),
    (
        "\" a\\nb \"",
        r#"{"type": "literal", "value": " a\nb "}"#,
        "<literal> a\r\nb </literal>",
    ),
    (
        "\"<&\\\"é\"",
        r#"{"type": "literal", "value": "<&\"\u00e9"}"#,
        "<literal>&lt;<![CDATA[&]]>&quot;&#xE9;</literal>",
    ),
    (
        "\"\"",
        r#"{"type": "literal", "value": ""}"#,
        "<literal/>",
    ),
    (
        "\"1\"^^<http://www.w3.org/2001/XMLSchema#integer>",
        r#"{"type": "literal", "value": "1", "datatype": "http://www.w3.org/2001/XMLSchema#integer"}"#,
        r#"<literal datatype="http://www.w3.org/2001/XMLSchema#integer">1</literal>"#,
    ),
    (
        "\"a\"@en",
        r#"{"type": "literal", "value": "a", "xml:lang": "EN"}"#,
        r#"<literal xml:lang="en">a</literal>"#,
    ),
    (
        "\"a\"@en--ltr",
        r#"{"type": "literal", "value": "a", "xml:lang": "en", "its:dir": "ltr"}"#,
        r#"<literal xml:lang="en" its:dir="ltr">a</literal>"#,
    ),
    (
        "<<( <urn:a> <urn:b> \"c\" )>>",
        r#"{"type": "triple", "value": {
            "subject": {"type": "uri", "value": "urn:a"},
            "predicate": {"type": "uri", "value": "urn:b"},
            "object": {"type": "literal", "value": "c"}}}"#,
        "<triple><subject><uri>urn:a</uri></subject>
         <predicate><uri>urn:b</uri></predicate>
         <object><literal>c</literal></object></triple>",
    ),
];

#[test]
fn json_and_xml_keep_each_kind_of_term() {
    for (triples, in_json, in_xml) in TERMS {
        let expected = rows("x y", &[&[triples, ""], &["", URI], &["", ""]]);
        let first = r#"{"y": {"type": "uri", "value": "urn:a"}}"#;
        let text = json(&format!("{{\"x\": {in_json}}}, {first}, {{}}"));
        assert_reads(ResultFormat::Json, &text, &expected);
        let first = "<binding name='y'><uri>urn:a</uri></binding>";
        let text = xml(&format!(
            "<result><binding \
             name=\"x\">{in_xml}</binding></result><result>{first}</\
             result><result/>"
        ));
        assert_reads(ResultFormat::Xml, &text, &expected);
    }
}

#[test]
fn yes_or_no_in_json_and_xml() {
    for (text, answer) in [("true", true), ("false", false)] {
        let json = format!(r#"{{"head": {{}}, "boolean": {text}}}"#);
        assert_eq!(
            read(ResultFormat::Json, &json),
            Ok(QueryResult::Boolean(answer))
        );
        let xml = format!(
            "<s:sparql xmlns:s='http://www.w3.org/2005/sparql-results#'>\
             <s:head/><s:boolean>{text}</s:boolean></s:sparql>"
        );
        assert_eq!(
            read(ResultFormat::Xml, &xml),
            Ok(QueryResult::Boolean(answer))
        );
    }
}

#[track_caller]
fn refused(format: ResultFormat, text: &str, why: &str) {
    match read(format, text) {
        Err(FormatError::Wrong(message)) => {
            assert!(message.contains(why), "{message:?} for {text}");
        },
        other => panic!("{other:?} for {text}"),
    }
}

#[test]
fn wrong_json_is_refused() {
    let row = |term: &str| json(&format!("{{\"x\": {term}}}"));
    for (text, why) in [
        (json("{\"z\": 1}"), "invalid type"),
        (
            json(r#"{"z": {"type": "uri", "value": "urn:a"}}"#),
            "\"z\", which is not in the head",
        ),
        (
            json(
                r#"{"x": {"type": "uri", "value": "urn:a"},
                    "x": {"type": "uri", "value": "urn:a"}}"#,
            ),
            "two values for \"x\"",
        ),
        (
            JSON.replace("ROWS", "").replace("\"y\"", "\"x\""),
            "twice",
        ),
        (row(r#"{"type": "uri", "value": "a b"}"#), "a b"),
        (
            row(r#"{"type": "typed-literal", "value": "1"}"#),
            "typed-literal",
        ),
        (
            row(r#"{"type": "uri", "value": "urn:a", "xml:lang": "en"}"#),
            "\"uri\"",
        ),
        (
            row(r#"{"type": "literal", "value": "a", "its:dir": "ltr"}"#),
            "needs a language",
        ),
        (
            row(
                r#"{"type": "literal", "value": "a", "xml:lang": "en",
                    "its:dir": "up"}"#,
            ),
            "\"up\"",
        ),
        (r#"{"head": {}}"#.to_owned(), "it needs head.vars"),
        (
            r#"{"head": {"vars": []}, "boolean": true}"#.to_owned(),
            "it needs head.vars",
        ),
        (r#"{"boolean": true}"#.to_owned(), "head"),
        (json("") + "{}", "trailing"),
    ] {
        refused(ResultFormat::Json, &text, why);
    }
}

#[test]
fn wrong_xml_is_refused() {
    let row = |term: &str| {
        xml(&format!(
            "<result><binding name='x'>{term}</binding></result>"
        ))
    };
    for (text, why) in [
        (row(""), "a term is missing"),
        (
            row("<uri>urn:a</uri><uri>urn:a</uri>"),
            "<uri> has no place",
        ),
        (row("<uri>urn:a</url>"), "</url> has no start"),
        (row("<uri>&euro;</uri>"), "no reference"),
        (row("<uri>&#0;</uri>"), "no reference"),
        (row("<literal>a</literal>b"), "\"b\" has no place"),
        (row("<other:uri/>"), "\"other\" has no namespace"),
        (
            row("<uri xmlns=''>urn:a</uri>"),
            "not in the namespace",
        ),
        (row("<uri a='1' a='2'>urn:a</uri>"), "twice"),
        (
            row("<triple><subject/></triple>"),
            "a term is missing",
        ),
        (
            xml("<result><binding/></result>"),
            "\"name\" is missing",
        ),
        (
            xml("").replace("<?xml version=\"1.0\" encoding=\"UTF-8\"?>", "") +
                "<a/>",
            "a second element",
        ),
        (xml("") + "x", "text outside"),
        (
            xml("").replace("UTF-8", "ISO-8859-1"),
            "must be UTF-8",
        ),
        (
            xml("").replace(
                "<sparql ",
                "<!DOCTYPE sparql [<!ENTITY a 'b'>]><sparql ",
            ),
            "a document type is not read",
        ),
        (xml("").replace("</sparql>", ""), "ends too early"),
        (
            row(&format!(
                "<uri {}>urn:a</uri>",
                (0..70)
                    .fold(String::new(), |all, n| all + &format!("a{n}='' "))
            )),
            "too many attributes",
        ),
        (String::new(), "ends too early"),
        (
            row(&"<triple>".repeat(300)),
            "<triple> has no place",
        ),
        (
            xml(&"<a xmlns='urn:a'>".repeat(300)),
            "not in the namespace",
        ),
        (
            xml("").replace("<results></results>", "<boolean>1</boolean>"),
            "can't have variables",
        ),
    ] {
        refused(ResultFormat::Xml, &text, why);
    }
}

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
