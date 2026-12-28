//! Which documents are the same one for a product.

use {
    super::*,
    crate::{index::Document, product::Input},
};

/// The data and the shapes of this question.
fn validated(question: Question) -> (Input, Input) {
    match question.asked {
        Asked::Validation { data, shapes, .. } => (data, shapes),
        other => panic!("{other:?}"),
    }
}

/// The data and the shapes of the example, after this change to its index.
async fn after(edit: impl FnOnce(&mut Case)) -> (Input, Input) {
    validated(asked_after("report-1/violates", edit).await.unwrap())
}

/// Puts the file of the data behind the name of the shapes too.
fn share(case: &mut Case) -> &mut Document {
    let at = |name: &str| {
        let mut all = case.documents.iter();
        all.position(|document| document.name.as_str() == name)
    };
    let (data, shapes) = (at("data").unwrap(), at("shapes").unwrap());
    let name = case.documents[shapes].name.clone();
    case.documents[shapes] = case.documents[data].clone();
    case.documents[shapes].name = name;
    &mut case.documents[shapes]
}

#[tokio::test]
async fn a_document_is_the_same_only_with_the_same_file_and_base() {
    let (data, shapes) = after(|_| ()).await;
    assert!(data.is_same(&data.clone()));
    assert!(!data.is_same(&shapes) && !shapes.is_same(&data));

    let (data, shapes) = after(|case| _ = share(case)).await;
    assert!(data.is_same(&shapes) && shapes.is_same(&data));

    let (data, shapes) = after(|case| {
        share(case).base = Some("http://example.org/other".parse().unwrap());
    })
    .await;
    assert!(!data.is_same(&shapes) && !shapes.is_same(&data));
}
