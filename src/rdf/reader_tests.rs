//! Tests of the reader. The lines follow the grammars of the W3C.

use super::*;

async fn read_as(
    text: &str,
    version: RdfVersion,
    places: TermPlaces,
) -> Result<Vec<Fact>, ReadError> {
    let mut reader = FactReader::new(text.as_bytes(), FactSyntax::NQuads);
    reader = reader.version(version).places(places);
    let mut facts = Vec::new();
    while let Some(fact) = reader.next().await? {
        facts.push(fact);
    }
    Ok(facts)
}

async fn read(text: &str) -> Result<Vec<Fact>, ReadError> {
    read_as(text, RdfVersion::Rdf12, TermPlaces::Standard).await
}

fn lines(facts: &[Fact]) -> String {
    facts
        .iter()
        .map(|fact| {
            fact.to_string() +
                "
"
        })
        .collect()
}

async fn written(text: &str) -> String {
    let facts = read(text)
        .await
        .unwrap_or_else(|error| panic!("{text:?}: {error}"));
    lines(&facts)
}

#[tokio::test]
async fn right_lines_are_read() {
    for (line, expected) in [
        (
            "<urn:a> <urn:b> <urn:c> .",
            "<urn:a> <urn:b> <urn:c> .\n",
        ),
        (
            "<urn:a><urn:b><urn:c>.",
            "<urn:a> <urn:b> <urn:c> .\n",
        ),
        (
            "\t<urn:a> <urn:b> _:c.d. # note",
            "<urn:a> <urn:b> _:c.d .\n",
        ),
        (
            "_:1 <urn:b> \"x\" <urn:g> .",
            "_:1 <urn:b> \"x\" <urn:g> .\n",
        ),
        ("_:a<urn:b>_:c _:g.", "_:a <urn:b> _:c _:g .\n"),
        (
            "<urn:a> <urn:b> \"a\\tb\\u00E9\\U0001F600\\\"\\\\\" .",
            "<urn:a> <urn:b> \"a\\tb\u{e9}\u{1F600}\\\"\\\\\" .\n",
        ),
        (
            "<urn:a> <urn:b> \"\\u0000\\b\" .",
            "<urn:a> <urn:b> \"\\u0000\\u0008\" .\n",
        ),
        (
            "<urn:a> <urn:b> \"x\"^^<http://www.w3.org/2001/XMLSchema#string> \
             .",
            "<urn:a> <urn:b> \"x\" .\n",
        ),
        (
            "<urn:a> <urn:b> \"01\"^^<urn:int> .",
            "<urn:a> <urn:b> \"01\"^^<urn:int> .\n",
        ),
        (
            "<urn:a> <urn:b> \"x\"@en-GB--rtl .",
            "<urn:a> <urn:b> \"x\"@en-GB--rtl .\n",
        ),
        (
            "<urn:a> <urn:b> <<(_:s <urn:p> <<( <urn:x> <urn:y> \"z\"@en )>> \
             )>>.",
            "<urn:a> <urn:b> <<( _:s <urn:p> <<( <urn:x> <urn:y> \"z\"@en )>> \
             )>> .\n",
        ),
        (
            "<urn:\\u00E9> <urn:b> <urn:c> .",
            "<urn:\u{e9}> <urn:b> <urn:c> .\n",
        ),
        ("VERSION \"1.2\" # yes", ""),
        ("", ""),
        ("  # only a comment", ""),
    ] {
        assert_eq!(written(line).await, expected, "{line}");
    }
}

#[tokio::test]
async fn wrong_lines_are_refused() {
    let mut accepted = Vec::new();
    for line in [
        "<urn:a> <urn:b> <urn:c>",
        "<urn:a> <urn:b> .",
        "<urn:a> <urn:b> <urn:c> , <urn:d> .",
        "<urn:a> <urn:b> <urn:c> . <urn:a> <urn:b> <urn:d> .",
        "<urn:a> <urn:b> <urn:c> <urn:g> <urn:h> .",
        "<a> <urn:b> <urn:c> .",
        "<urn:a b> <urn:b> <urn:c> .",
        "<urn:a\\u0020b> <urn:b> <urn:c> .",
        "<urn:a\\n> <urn:b> <urn:c> .",
        "<urn:a <urn:b> <urn:c> .",
        "\"x\" <urn:b> <urn:c> .",
        "<urn:a> _:b <urn:c> .",
        "<urn:a> \"b\" <urn:c> .",
        "<urn:a> <urn:b> <urn:c> \"g\" .",
        "<urn:a> <urn:b> _: .",
        "<urn:a> <urn:b> _:-a .",
        "<urn:a> <urn:b> _:a:b .",
        "<urn:a> <urn:b> 'x' .",
        "<urn:a> <urn:b> 1 .",
        "<urn:a> <urn:b> \"x .",
        "<urn:a> <urn:b> \"x\\\" .",
        "<urn:a> <urn:b> \"\\a\" .",
        "<urn:a> <urn:b> \"\\u12\" .",
        "<urn:a> <urn:b> \"\\u12\u{e9}\" .",
        "<urn:a> <urn:b> \"\\uD800\" .",
        "<urn:a> <urn:b> \"\\U00110000\" .",
        "<urn:a> <urn:b> \"\\u+123\" .",
        "<urn:a> <urn:b> \"x\"@ .",
        "<urn:a> <urn:b> \"x\"@1 .",
        "<urn:a> <urn:b> \"x\"@en- .",
        "<urn:a> <urn:b> \"x\"@waytoolongtag .",
        "<urn:a> <urn:b> \"x\"@en--LTR .",
        "<urn:a> <urn:b> \"x\"@en--up .",
        "<urn:a> <urn:b> \"x\"@en--ltr--rtl .",
        "<urn:a> <urn:b> \"x\"^^\"y\" .",
        "<urn:a> <urn:b> \"x\"^^<http://www.w3.org/1999/02/22-rdf-syntax-ns#langString> .",
        "<<( <urn:a> <urn:b> <urn:c> )>> <urn:b> <urn:c> .",
        "<urn:a> <urn:b> <<( <urn:a> <urn:b> )>> .",
        "<urn:a> <urn:b> <<( <urn:a> <urn:b> <urn:c> .",
        "<urn:a> <urn:b> << <urn:a> <urn:b> <urn:c> >> .",
        "<urn:a> <urn:b> <<( \"x\" <urn:b> <urn:c> )>> .",
        "@prefix a: <urn:a> .",
        "VERSION 1.2",
        "version \"1.2\"",
        "\u{feff}<urn:a> <urn:b> <urn:c> .",
        "\u{a0}<urn:a> <urn:b> <urn:c> .",
    ] {
        if read(line).await.is_ok() {
            accepted.push(line);
        }
    }
    assert!(accepted.is_empty(), "accepted: {accepted:#?}");
}

#[tokio::test]
async fn triples_have_no_graph() {
    let line = "<urn:a> <urn:b> <urn:c> <urn:g> .";
    assert!(
        FactReader::new(line.as_bytes(), FactSyntax::NTriples)
            .next()
            .await
            .is_err()
    );
    assert_eq!(read(line).await.unwrap().len(), 1);
}

#[tokio::test]
async fn rdf_11_has_no_new_things() {
    for line in [
        "<urn:a> <urn:b> \"x\"@en--ltr .",
        "<urn:a> <urn:b> <<( <urn:a> <urn:b> <urn:c> )>> .",
        "VERSION \"1.1\"",
    ] {
        let error = read_as(line, RdfVersion::Rdf11, TermPlaces::Standard)
            .await
            .unwrap_err();
        assert!(
            matches!(error.kind, ReadErrorKind::NotInRdf11(_)),
            "{error}"
        );
    }
    assert!(
        read_as(
            "_:a:b <urn:b> _::c .",
            RdfVersion::Rdf11,
            TermPlaces::Standard
        )
        .await
        .is_ok()
    );
}

#[tokio::test]
async fn generalized_facts_have_any_term_anywhere() {
    let line = "\"x\" _:p <<( \"y\" \"z\" _:b )>> \"g\" .";
    assert_eq!(
        read_as(line, RdfVersion::Rdf12, TermPlaces::Generalized)
            .await
            .unwrap()[0]
            .to_string(),
        line
    );
}

#[tokio::test]
async fn every_line_end_counts_once() {
    let text = "<urn:a> <urn:b> <urn:c> .\r\n\r\n# x\r<urn:a> <urn:b> <urn:d> \
                .\n\nwrong";
    let error = read(text).await.unwrap_err();
    assert_eq!(error.line, 6, "{error}");
}

#[tokio::test]
async fn a_line_that_is_cut_into_single_bytes_is_the_same() {
    let text = "<urn:a> <urn:b> \"caf\u{e9}\" .\r\n<urn:a> <urn:b> <urn:d> .";
    let source = OneByte(text.as_bytes());
    let mut reader = FactReader::new(source, FactSyntax::NTriples);
    let mut facts = Vec::new();
    while let Some(fact) = reader.next().await.unwrap() {
        facts.push(fact);
    }
    assert_eq!(lines(&facts), written(text).await);
}

#[tokio::test]
async fn limits_are_errors_of_their_own() {
    let long = format!(
        "<urn:a> <urn:b> \"{}\" .",
        "x".repeat(1024 * 1024)
    );
    let error = read(&long).await.unwrap_err();
    assert!(error.kind.is_limit(), "{error}");
    let deep = format!(
        "<urn:a> <urn:b> {}",
        "<<( <urn:a> <urn:b> ".repeat(10_000)
    );
    let error = read(&deep).await.unwrap_err();
    assert!(
        matches!(error.kind, ReadErrorKind::TooDeep { .. }),
        "{error}"
    );
}

#[tokio::test]
async fn nothing_comes_after_an_error() {
    let bytes = b"<urn:a> <urn:b> \"\xff\" .\n<urn:a> <urn:b> <urn:c> .\n";
    let mut reader = FactReader::new(&bytes[..], FactSyntax::NTriples);
    assert!(matches!(
        reader.next().await.unwrap_err().kind,
        ReadErrorKind::NotUtf8
    ));
    assert!(reader.next().await.unwrap().is_none());
}

#[tokio::test]
async fn capitals_in_a_language_tag_do_not_count() {
    let facts =
        read("<urn:a> <urn:b> \"x\"@en-GB .\n<urn:a> <urn:b> \"x\"@EN-gb .")
            .await
            .unwrap();
    assert_eq!(facts[0], facts[1]);
    assert_eq!(
        std::collections::HashSet::from([&facts[0], &facts[1]]).len(),
        1
    );
    assert_ne!(facts[0].to_string(), facts[1].to_string());
}

/// Gives one byte at a time.
struct OneByte<'b>(&'b [u8]);

impl tokio::io::AsyncRead for OneByte<'_> {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        if let Some((first, rest)) = self.0.split_first() {
            buf.put_slice(&[*first]);
            self.0 = rest;
        }
        std::task::Poll::Ready(Ok(()))
    }
}
