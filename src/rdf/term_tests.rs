//! Tests of the constructors: a term that is made is a term that can be read.

use {
    super::{
        BlankLabel,
        Direction,
        Fact,
        FactReader,
        FactSyntax,
        LanguageTag,
        Literal,
        LiteralKind,
        Term,
        TermError,
        TripleTerm,
    },
    crate::index::IriText,
};

const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";

fn iri(text: &str) -> IriText { IriText::new(text).unwrap() }

fn node(label: &str) -> BlankLabel { BlankLabel::new(label).unwrap() }

#[test]
fn labels_are_checked() {
    for good in ["a", "0", "_x", "a.b", "a-b", "caf\u{e9}", "a\u{b7}"] {
        assert_eq!(node(good).as_str(), good);
    }
    for bad in ["", "_:a", "a:b", "a.", "-a", ".a", "a b", "a\n", "a>"] {
        let error = BlankLabel::new(bad).unwrap_err();
        assert_eq!(error.value(), bad);
    }
    assert!("a b".parse::<BlankLabel>().is_err());
}

#[test]
fn language_tags_are_checked() {
    for good in ["en", "en-GB", "de-1996", "x", "abcdefgh-12345678"] {
        assert_eq!(LanguageTag::new(good).unwrap().as_str(), good);
    }
    for bad in [
        "",
        "-",
        "en-",
        "-en",
        "en--gb",
        "e1",
        "en_GB",
        "en-G_B",
        "en-abcdefghi",
        "abcdefghi",
        "\u{e9}",
    ] {
        assert!(LanguageTag::new(bad).is_err(), "{bad}");
    }
    let error = "ar--rtl".parse::<LanguageTag>().unwrap_err();
    assert!(
        error.to_string().contains("language tag"),
        "{error}"
    );
}

#[test]
fn a_literal_has_one_form() {
    let string = iri("http://www.w3.org/2001/XMLSchema#string");
    let typed = Literal::typed("a", string).unwrap();
    assert_eq!(typed, Literal::string("a"));
    assert_eq!(typed.kind(), &LiteralKind::String);
    for name in ["langString", "dirLangString"] {
        let datatype = iri(&format!("{RDF}{name}"));
        assert_eq!(
            Literal::typed("a", datatype.clone()),
            Err(TermError::LanguageMissing(datatype))
        );
    }
}

#[test]
fn nesting_has_an_end() {
    let deeper = |term: Term| TripleTerm::new(node("s"), iri("urn:p"), term);
    let mut term = Term::from(node("o"));
    for _ in 0..TripleTerm::MAX_DEPTH {
        term = deeper(term).unwrap().into();
    }
    let limit = TripleTerm::MAX_DEPTH;
    assert_eq!(
        deeper(term.clone()),
        Err(TermError::TooDeep { limit })
    );
    // The depth counts in each place, not only in the object.
    let first = TripleTerm::new(term.clone(), iri("urn:p"), node("o"));
    assert_eq!(first, Err(TermError::TooDeep { limit }));
    let second = TripleTerm::new(node("s"), term, node("o"));
    assert_eq!(second, Err(TermError::TooDeep { limit }));
}

#[tokio::test]
async fn what_is_made_can_be_read_again() {
    let arabic = LanguageTag::new("ar").unwrap();
    let text = "\u{645} \"quoted\" \\ \n\r\t \u{0}\u{1}\u{7f}";
    let mut nested = Term::from(node("a.b"));
    for _ in 0..TripleTerm::MAX_DEPTH {
        nested = TripleTerm::new(node("s"), iri("urn:p"), nested)
            .unwrap()
            .into();
    }
    let objects = [
        Term::from(iri("urn:caf\u{e9}")),
        node("0").into(),
        Literal::string(text).into(),
        Literal::typed("x", iri("urn:type")).unwrap().into(),
        Literal::in_language(text, arabic.clone()).into(),
        Literal::with_direction("a", arabic.clone(), Direction::RightToLeft)
            .into(),
        Literal::with_direction("a", arabic, Direction::LeftToRight).into(),
        nested,
    ];
    for object in objects {
        let plain = Fact::new(node("s"), iri("urn:p"), object);
        let named = plain.clone().in_graph(iri("urn:g"));
        assert_ne!(plain, named);
        for fact in [plain, named] {
            let line = fact.to_string();
            let mut reader =
                FactReader::new(line.as_bytes(), FactSyntax::NQuads);
            let read = reader.next().await.unwrap().unwrap();
            assert_eq!(read, fact, "{line}");
        }
    }
}
