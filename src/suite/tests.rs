//! Tests of suites in a folder and in a crate.

use {
    super::{Suite, SuiteError},
    crate::index::Document,
    std::{borrow::Cow, fs},
    tempfile::TempDir,
    tokio::io::AsyncReadExt,
};

const INDEX: &str = r#"{
  "format": 1,
  "suite": { "id": "s", "title": "t", "source": "urn:s", "retrieved": null, "licence": "urn:l", "archive": null },
  "cases": [ {
    "id": "c", "name": "c", "iri": null, "title": "t", "origin": "own",
    "documents": [ { "name": "d", "path": "cases/d.nt", "media_type": "application/n-triples", "base": null,
      "declared_encoding": null, "derived_from": null,
      "sha256": "5891b5b522d5df086d0ff0b110fbd9d21bb4fc7163af34d08286a2e846f6be03" } ],
    "imports": [], "checks": []
  } ],
  "errata": []
}"#;
/// The content with the checksum in the index.
const CONTENT: &str = "hello\n";

fn folder(content: &str) -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir(folder.path().join("cases")).unwrap();
    fs::write(folder.path().join("index.json"), INDEX).unwrap();
    fs::write(folder.path().join("cases/d.nt"), content).unwrap();
    folder
}

fn document(suite: &Suite) -> Document {
    suite.index().cases[0].documents[0].clone()
}

async fn content(suite: &Suite) -> Result<String, SuiteError> {
    let mut text = String::new();
    suite
        .open(&document(suite))
        .await?
        .read_to_string(&mut text)
        .await
        .unwrap();
    Ok(text)
}

#[tokio::test]
async fn a_folder_and_a_crate_give_the_same() {
    let folder = folder(CONTENT);
    let in_folder = Suite::open_folder(folder.path()).await.unwrap();
    let in_crate = Suite::open_embedded(|path| {
        match path {
            "index.json" => Some(Cow::Borrowed(INDEX.as_bytes())),
            "cases/d.nt" => Some(Cow::Owned(CONTENT.as_bytes().to_vec())),
            _ => None,
        }
    })
    .unwrap();
    assert_eq!(in_folder.index(), in_crate.index());
    assert_eq!(content(&in_folder).await.unwrap(), CONTENT);
    assert_eq!(content(&in_crate).await.unwrap(), CONTENT);
    in_folder.verify().await.unwrap();
}

#[tokio::test]
async fn a_changed_file_is_refused_when_it_is_opened() {
    let folder = folder("hallo\n");
    let suite = Suite::open_folder(folder.path()).await.unwrap();
    assert!(matches!(
        content(&suite).await,
        Err(SuiteError::Checksum { .. })
    ));
    assert!(suite.verify().await.is_err());
}

#[tokio::test]
async fn a_missing_file_is_an_error() {
    let folder = folder(CONTENT);
    fs::remove_file(folder.path().join("cases/d.nt")).unwrap();
    let suite = Suite::open_folder(folder.path()).await.unwrap();
    assert!(matches!(
        content(&suite).await,
        Err(SuiteError::File { .. })
    ));
    let suite = Suite::open_embedded(|path| {
        (path == "index.json").then_some(Cow::Borrowed(INDEX.as_bytes()))
    })
    .unwrap();
    assert!(matches!(
        content(&suite).await,
        Err(SuiteError::NotEmbedded(_))
    ));
}

#[tokio::test]
async fn a_missing_index_is_an_error() {
    let empty = tempfile::tempdir().unwrap();
    assert!(matches!(
        Suite::open_folder(empty.path()).await,
        Err(SuiteError::Folder { .. })
    ));
    assert!(matches!(
        Suite::open_embedded(|_| None),
        Err(SuiteError::NotEmbedded(_))
    ));
}

#[cfg(unix)]
#[tokio::test]
async fn a_link_out_of_the_folder_is_refused() {
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("d.nt"), CONTENT).unwrap();
    let folder = folder(CONTENT);
    let path = folder.path().join("cases/d.nt");
    fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(outside.path().join("d.nt"), &path).unwrap();
    let suite = Suite::open_folder(folder.path()).await.unwrap();
    assert!(matches!(
        content(&suite).await,
        Err(SuiteError::Outside(_))
    ));
}

#[tokio::test]
async fn a_folder_is_not_a_document() {
    let folder = folder(CONTENT);
    let path = folder.path().join("cases/d.nt");
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    let suite = Suite::open_folder(folder.path()).await.unwrap();
    assert!(matches!(
        content(&suite).await,
        Err(SuiteError::NotAFile(_))
    ));
}
