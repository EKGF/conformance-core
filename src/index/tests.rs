//! Tests of the index: the example of the documentation, and each way to get it
//! wrong.

use {
    super::{
        Check,
        CheckKind,
        CheckQuestion,
        DocumentPart,
        Index,
        IndexError,
        Mistake,
    },
    std::fmt::Write as _,
};

const EXAMPLE: &str = include_str!("../../docs/index-example.json");
mod results;

const SCHEMA: &str = include_str!("../../schema/index-1.schema.json");

fn schema_of_types() -> String {
    let schema = schemars::generate::SchemaSettings::draft2020_12()
        .into_generator()
        .into_root_schema_for::<Index>();
    let mut json = serde_json::to_string_pretty(&schema).unwrap();
    json.push('\n');
    // Where a comment in the code starts a new line says nothing. An empty
    // line starts a new paragraph.
    let paragraphs: Vec<_> = json
        .split(r"\n\n")
        .map(|text| text.replace(r"\n", " "))
        .collect();
    paragraphs.join(r"\n\n")
}

/// The example with one text replaced. The text must occur.
fn changed(from: &str, to: &str) -> String {
    assert!(
        EXAMPLE.contains(from),
        "the example has no {from:?}"
    );
    EXAMPLE.replacen(from, to, 1)
}

fn read(json: &str) -> Result<Index, IndexError> {
    Index::from_json(json.as_bytes())
}

/// Whether the JSON Schema accepts the text, as a tool in another language
/// would see it.
fn schema_accepts(json: &str) -> bool {
    let schema = serde_json::from_str(SCHEMA).unwrap();
    let instance = serde_json::from_str(json).unwrap();
    jsonschema::validator_for(&schema)
        .unwrap()
        .is_valid(&instance)
}

fn mistake(json: &str) -> Mistake {
    match read(json) {
        Err(IndexError::Mistake(mistake)) => mistake,
        other => panic!("expected a mistake, got {other:?}"),
    }
}

#[test]
fn the_schema_file_is_that_of_the_types() {
    let generated = schema_of_types();
    if std::env::var_os("UPDATE_SCHEMA").is_some() {
        std::fs::write("schema/index-1.schema.json", &generated).unwrap();
        return;
    }
    assert!(
        generated == SCHEMA,
        "run the tests with UPDATE_SCHEMA=1 and look at the difference"
    );
}

#[test]
fn the_example_is_read_and_written_without_a_change() {
    let index = read(EXAMPLE).unwrap();
    assert_eq!(index.to_json().unwrap(), EXAMPLE);
    assert!(schema_accepts(EXAMPLE));
}

#[test]
fn the_example_has_every_kind() {
    let index = read(EXAMPLE).unwrap();
    let kinds: Vec<_> = index
        .cases
        .iter()
        .flat_map(|case| &case.checks)
        .map(Check::kind)
        .collect();
    for kind in CheckKind::ALL {
        assert!(
            kinds.contains(&kind),
            "the example has no check of the kind {kind}"
        );
    }
}

#[test]
fn each_kind_keeps_its_own_fields() {
    let index = read(EXAMPLE).unwrap();
    let checks = &index.case(&"family-1".parse().unwrap()).unwrap().checks;
    let entails = checks
        .iter()
        .find(|check| check.kind() == CheckKind::Entails)
        .unwrap();
    let CheckQuestion::Entails { premise, goal } = &entails.question else {
        panic!()
    };
    assert_eq!(premise.normative.as_str(), "premise");
    assert_eq!(premise.alternatives.len(), 1);
    assert_eq!(goal.normative.as_str(), "conclusion");
}

/// Both the reader and the schema refuse these.
#[test]
fn wrong_shapes_are_refused_by_the_reader_and_by_the_schema() {
    let cases = [
        (
            "an unknown field",
            "\"title\": \"A child",
            "\"note\": 1,\n      \"title\": \"A child",
        ),
        (
            "an unknown field of a check",
            "\"kind\": \"entails\",",
            "\"kind\": \"entails\", \"x\": 1,",
        ),
        (
            "an unknown kind",
            "\"kind\": \"entails\"",
            "\"kind\": \"maybe\"",
        ),
        (
            "a field of another kind",
            "\"kind\": \"consistent\",",
            "\"kind\": \"consistent\", \"goal\": \"a\",",
        ),
        (
            "a missing field",
            "\"kind\": \"consistent\",",
            "\"kind\": \"entails\",",
        ),
        (
            "no field for the datatypes",
            "\"recognized_datatypes\": null,",
            "",
        ),
        (
            "a datatype that is no IRI",
            "\"recognized_datatypes\": null",
            "\"recognized_datatypes\": [\"xsd integer\"]",
        ),
        ("no part", "\"part\": null,", ""),
        (
            "an unknown part",
            "\"part\": null",
            "\"part\": \"expected-raport\"",
        ),
        (
            "no reason field",
            ",\n          \"reason\": null",
            "",
        ),
        ("no kind", "\"kind\": \"consistent\",", ""),
        (
            "an unknown origin",
            "\"origin\": \"own\"",
            "\"origin\": \"mine\"",
        ),
        (
            "an unknown class",
            "\"class\": \"wrong-label\"",
            "\"class\": \"odd\"",
        ),
        (
            "a path out of the folder",
            "\"path\": \"cases/",
            "\"path\": \"../",
        ),
        (
            "an absolute path",
            "\"path\": \"cases/",
            "\"path\": \"/",
        ),
        (
            "a bad checksum",
            "\"sha256\": \"",
            "\"sha256\": \"g",
        ),
        (
            "a bad media type",
            "\"text/turtle\"",
            "\"turtle\"",
        ),
        (
            "three documents that are the same",
            "\"premise\",\n            \"premise-nt\"\n",
            "\"premise\",\n            \"premise-nt\",\n            \
             \"conclusion\"\n",
        ),
    ];
    let mut wrong = String::new();
    for (what, from, to) in cases {
        let json = changed(from, to);
        if !matches!(read(&json), Err(IndexError::Invalid(_))) {
            writeln!(wrong, "the reader accepts {what}").unwrap();
        }
        if schema_accepts(&json) {
            writeln!(wrong, "the schema accepts {what}").unwrap();
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

#[test]
fn a_newer_format_is_named_even_when_other_things_are_new_too() {
    let json = changed(
        "\"format\": 1,",
        "\"format\": 7, \"brand_new\": true,",
    );
    let error = read(&json).unwrap_err();
    assert!(
        matches!(error, IndexError::UnsupportedFormat { found: 7 }),
        "{error}"
    );
    let text = error.to_string();
    assert!(
        text.contains("format 7") && text.contains("format 1"),
        "{text}"
    );
    assert!(!schema_accepts(&json));
}

#[test]
fn a_field_that_occurs_twice_is_refused() {
    let json = changed("\"format\": 1,", "\"format\": 1, \"format\": 1,");
    assert!(matches!(read(&json), Err(IndexError::Invalid(_))));
}

#[test]
fn cases_must_be_sorted_and_differ_in_more_than_capitals() {
    assert!(matches!(
        mistake(&changed(
            "\"id\": \"family-1\"",
            "\"id\": \"zoo\""
        )),
        Mistake::NotSorted { .. }
    ));
    assert!(matches!(
        mistake(&changed(
            "\"id\": \"family-1\"",
            "\"id\": \"SYNTAX-1\""
        )),
        Mistake::CaseTwice(_)
    ));
}

#[test]
fn checks_must_fit_their_case() {
    let outside = changed(
        "\"id\": \"family-1/entails\"",
        "\"id\": \"syntax-1/entails\"",
    );
    assert!(matches!(
        mistake(&outside),
        Mistake::CheckOutsideCase { .. }
    ));
    let twice = changed(
        "\"id\": \"family-1/entails\"",
        "\"id\": \"family-1/Consistent\"",
    );
    assert!(matches!(mistake(&twice), Mistake::CheckTwice(_)));
}

#[test]
fn references_must_exist() {
    let document = changed(
        "\"goal\": \"conclusion\"",
        "\"goal\": \"nothing\"",
    );
    assert!(matches!(
        mistake(&document),
        Mistake::NoSuchDocument { .. }
    ));
    let origin = changed(
        "\"document\": \"premise\",\n            \"part\"",
        "\"document\": \"nothing\",\n            \"part\"",
    );
    assert!(matches!(
        mistake(&origin),
        Mistake::NoSuchDocument { .. }
    ));
    let itself = changed(
        "\"document\": \"premise\",\n            \"part\"",
        "\"document\": \"premise-nt\",\n            \"part\"",
    );
    assert!(matches!(
        mistake(&itself),
        Mistake::NotDerivedFromOriginal { .. }
    ));
    let erratum = changed(
        "\"id\": \"label-of-syntax-1\"",
        "\"id\": \"other\"",
    );
    assert!(matches!(
        mistake(&erratum),
        Mistake::NoSuchErratum { .. }
    ));
}

#[test]
fn names_must_not_repeat() {
    let document = changed(
        "\"name\": \"premise-nt\"",
        "\"name\": \"premise\"",
    );
    assert!(matches!(
        mistake(&document),
        Mistake::DocumentTwice { .. }
    ));
    let same = changed(
        "\"premise\",\n            \"premise-nt\"\n",
        "\"premise\",\n            \"premise\"\n",
    );
    assert!(matches!(
        mistake(&same),
        Mistake::DocumentsOfCheck(_)
    ));
    let path = changed(
        "cases/family-1/conclusion.nt",
        "cases/family-1/PREMISE.nt",
    );
    assert!(matches!(
        mistake(&path),
        Mistake::PathsDifferInCase { .. }
    ));
}

#[test]
fn errata_labels_and_imports_must_not_repeat() {
    let change = |edit: fn(&mut Index)| {
        let mut index = read(EXAMPLE).unwrap();
        edit(&mut index);
        index.validate().unwrap_err()
    };
    let erratum = change(|index| index.errata.push(index.errata[0].clone()));
    assert!(matches!(erratum, Mistake::ErratumTwice(_)));
    let import = change(|index| {
        let imports = &mut index.cases[0].imports;
        imports.push(imports[0].clone());
    });
    assert!(matches!(import, Mistake::ImportTwice { .. }));
    let label = change(|index| {
        let profiles = &mut index.cases[0].checks[0].profiles;
        profiles.push(profiles[0].clone());
    });
    assert!(matches!(label, Mistake::LabelTwice(_)));
    let no_erratum = change(|index| {
        index.cases[0].checks[0].corrected = Some(CheckKind::Inconsistent);
    });
    assert!(matches!(no_erratum, Mistake::Corrected(_)));
    let no_opposite = change(|index| {
        let checks = index.cases.iter_mut().flat_map(|case| &mut case.checks);
        checks
            .filter(|check| !check.errata.is_empty())
            .for_each(|check| {
                check.corrected = Some(CheckKind::Read);
            });
    });
    assert!(matches!(no_opposite, Mistake::Corrected(_)));
    let none = change(|index| index.cases[0].checks[0].profiles.clear());
    assert!(matches!(none, Mistake::NoProfile(_)));
}

#[test]
fn recognized_datatypes_are_a_sorted_list_of_a_check_with_a_premise() {
    let index = read(EXAMPLE).unwrap();
    let with = |kind: CheckKind, datatypes: &[&str]| {
        let mut index = index.clone();
        let checks = index.cases.iter_mut().flat_map(|case| &mut case.checks);
        for check in checks.filter(|check| check.kind() == kind) {
            let list = datatypes.iter().map(|d| d.parse().unwrap()).collect();
            check.recognized_datatypes = Some(list);
        }
        index
    };
    for kind in CheckKind::ALL {
        let premise = matches!(
            kind,
            CheckKind::Consistent |
                CheckKind::Inconsistent |
                CheckKind::Entails |
                CheckKind::NotEntails |
                CheckKind::Closure
        );
        for list in [&[][..], &["urn:B", "urn:a"]] {
            let changed = with(kind, list);
            let result = changed.validate();
            if premise {
                assert_eq!(result, Ok(()), "{kind}");
                let json = changed.to_json().unwrap();
                assert_eq!(read(&json).unwrap(), changed);
                assert!(schema_accepts(&json));
            } else {
                assert!(
                    matches!(result, Err(Mistake::DatatypesWithoutPremise(_))),
                    "{kind}"
                );
            }
        }
    }
    for list in [["urn:a", "urn:B"], ["urn:a", "urn:a"]] {
        assert!(matches!(
            with(CheckKind::Entails, &list).validate(),
            Err(Mistake::DatatypesNotSorted(_))
        ));
    }
}

#[test]
fn an_import_has_a_document_or_a_reason() {
    let index = read(EXAMPLE).unwrap();
    for (document, reason, good) in [
        (true, None, true),
        (false, Some("not free"), true),
        (true, Some("not free"), false),
        (false, None, false),
        (false, Some(" "), false),
    ] {
        let mut index = index.clone();
        let import = &mut index.cases[0].imports[0];
        if !document {
            import.document = None;
        }
        import.reason = reason.map(str::to_owned);
        match index.validate() {
            Ok(()) => assert!(good, "{document} {reason:?}"),
            Err(Mistake::ImportReason { .. }) => {
                assert!(!good, "{document} {reason:?}");
            },
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn a_part_is_in_no_question_and_in_no_import() {
    let mut index = read(EXAMPLE).unwrap();
    let case = &mut index.cases[0];
    let version = case
        .documents
        .iter_mut()
        .find(|document| document.derived_from.is_some())
        .unwrap();
    version.derived_from.as_mut().unwrap().part =
        Some(DocumentPart::ExpectedFacts);
    let name = version.name.clone();
    // It is one of the alternatives of a premise.
    assert!(matches!(
        index.validate(),
        Err(Mistake::AnswerInQuestion { .. })
    ));
    index.cases[0].checks.clear();
    assert_eq!(index.validate(), Ok(()));
    index.cases[0].imports[0].document = Some(name);
    assert!(matches!(
        index.validate(),
        Err(Mistake::ImportOfPart { .. })
    ));
}

#[test]
fn facts_are_the_document_itself_or_our_conversion() {
    let index = read(EXAMPLE).unwrap();
    let case = index.case(&"family-1".parse().unwrap()).unwrap();
    let facts = |name: &str| {
        case.as_facts(&name.parse().unwrap())
            .map(|d| d.name.as_str())
    };
    assert_eq!(facts("premise"), Some("premise-nt"));
    assert_eq!(facts("conclusion"), Some("conclusion"));
    assert_eq!(facts("import-1"), None);
}
