//! Each format, with what its standard allows and what it doesn't.

use super::*;

pub(super) const URI: &str = "<urn:a>";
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
        // No variable is the same as none that is named.
        let json = json.replace("{}", "{\"vars\": []}");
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
pub(super) fn refused(format: ResultFormat, text: &str, why: &str) {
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
            r#"{"head": {"vars": ["x"]}, "boolean": true}"#.to_owned(),
            "it needs head.vars",
        ),
        (r#"{"boolean": true}"#.to_owned(), "head"),
        (json("") + "{}", "trailing"),
    ] {
        refused(ResultFormat::Json, &text, why);
    }
}

/// Only the attribute of the ITS vocabulary is a direction.
#[test]
fn another_dir_in_xml_is_no_direction() {
    let expected = rows("x y", &[&["\"a\"@en", ""]]);
    for other in ["dir='ltr'", "xmlns:o='urn:other' o:dir='ltr'"] {
        let text = xml(&format!(
            "<result><binding name='x'><literal xml:lang='en' \
             {other}>a</literal></binding></result>"
        ));
        assert_reads(ResultFormat::Xml, &text, &expected);
    }
}

/// A namespace counts in its element and not after it.
#[test]
fn a_namespace_in_xml_ends_with_its_element() {
    let results = "http://www.w3.org/2005/sparql-results#";
    let two = |first: &str, second: &str| {
        xml(&format!(
            "<result><binding name='x'>{first}</binding><binding \
             name='y'>{second}</binding></result>"
        ))
    };
    let inside = format!("<p:uri xmlns:p='{results}'>urn:a</p:uri>");
    let empty = format!("<p:literal xmlns:p='{results}'/>");
    let expected = rows("x y", &[&[URI, "\"\""]]);
    assert_reads(
        ResultFormat::Xml,
        &two(&inside, &empty),
        &expected,
    );
    for first in [&inside, &empty] {
        let text = two(first, "<p:uri>urn:a</p:uri>");
        refused(ResultFormat::Xml, &text, "\"p\" has no namespace");
    }
    // Inside, a prefix can have another meaning for a while.
    let text = format!(
        "<p:sparql xmlns:p='{results}'><p:head><p:variable \
         name='x'/><p:variable \
         name='y'/></p:head><p:results><p:result><p:binding name='x'><uri \
         xmlns='{results}' xmlns:p='urn:n'>urn:a</uri></p:binding><p:binding \
         name='y'><p:literal/></p:binding></p:result></p:results></p:sparql>"
    );
    assert_reads(ResultFormat::Xml, &text, &expected);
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
            row("<uri xmlns:p='n' xmlns:q='n' p:a='' q:a=''>urn:a</uri>"),
            "twice",
        ),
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
