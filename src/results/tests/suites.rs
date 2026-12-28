//! The original results of other suites against their conversions, which
//! another program made.

use {
    super::*,
    crate::{
        index::DocumentPart,
        rdf::{FactReader, FactSet, FactSyntax},
        suite::Suite,
    },
    tokio::io::AsyncReadExt,
};

/// Runs only when `CONFORMANCE_SUITES` names a folder with suites, such as the
/// one of `sparql-conformance`.
#[tokio::test]
async fn the_original_results_and_their_conversions_are_the_same() {
    let Some(folder) = std::env::var_os("CONFORMANCE_SUITES") else {
        return;
    };
    let mut wrong = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let suite = Suite::open_folder(entry.unwrap().path()).await.unwrap();
        let mut count = 0;
        for case in &suite.index().cases {
            for document in &case.documents {
                let Some(from) = &document.derived_from else {
                    continue
                };
                let original = case.document(&from.document).unwrap();
                let format = ResultFormat::of(&original.media_type);
                let solutions = Some(DocumentPart::ExpectedSolutions);
                let (Some(format), true) = (format, from.part == solutions)
                else {
                    continue;
                };
                let mut text = Vec::new();
                let mut file = suite.open(original).await.unwrap();
                file.read_to_end(&mut text).await.unwrap();
                let source = suite.open(document).await.unwrap();
                let mut facts = FactReader::new(source, FactSyntax::NQuads);
                let mut set = FactSet::new(LIMIT);
                while let Some(fact) = facts.next().await.unwrap() {
                    set.insert(fact).unwrap();
                }
                let converted = QueryResult::from_facts(&set, LIMIT).unwrap();
                count += 1;
                let how = match (format.read(&text, LIMIT), converted) {
                    (Ok(QueryResult::Rows(a)), QueryResult::Rows(b)) => {
                        match same(&a, &b) {
                            SAME => continue,
                            other => format!("{other:?}"),
                        }
                    },
                    (Ok(a), b) if a == b => continue,
                    (a, b) => format!("{a:?} {b:?}"),
                };
                wrong.push(format!("{}: {how}", original.path));
            }
        }
        println!("{}: {count} results", suite.index().suite.id);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
