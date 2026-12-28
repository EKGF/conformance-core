//! The small values of the index, each with its own rule.

use crate::text::text_type;

/// The longest path or id, in characters.
const MAX_LENGTH: usize = 120;

fn is_segment(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') &&
        text.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn is_name(text: &str) -> bool { text.len() <= MAX_LENGTH && is_segment(text) }

text_type! {
    /// The id of a suite, such as `w3c-owl2-2009`.
    SuiteId, "suite id",
    rule: "at most 120 of A-Z a-z 0-9 . _ -, and the first is not . or -",
    pattern: "^[A-Za-z0-9_][A-Za-z0-9._-]{0,119}$",
    check: is_name,
    good: ["w3c-owl2-2009", "own"],
    bad: ["", ".", "..", "-x", "a/b", "a b"],
}

text_type! {
    /// The id of a case. It may be the name of a folder.
    CaseId, "case id",
    rule: "at most 120 of A-Z a-z 0-9 . _ -, and the first is not . or -",
    pattern: "^[A-Za-z0-9_][A-Za-z0-9._-]{0,119}$",
    check: is_name,
    good: ["WebOnt-I5.5-005", "x"],
    bad: ["", "..", "a/b", "a:b", "caf\u{e9}"],
}

text_type! {
    /// The name of a document inside its case, such as `premise`.
    DocumentName, "document name",
    rule: "at most 120 of A-Z a-z 0-9 . _ -, and the first is not . or -",
    pattern: "^[A-Za-z0-9_][A-Za-z0-9._-]{0,119}$",
    check: is_name,
    good: ["premise", "import-1"],
    bad: ["", ".hidden", "a/b"],
}

text_type! {
    /// The name of a file outside the suite, such as the official archive.
    FileName, "file name",
    rule: "at most 120 of A-Z a-z 0-9 . _ -, and the first is not . or -",
    pattern: "^[A-Za-z0-9_][A-Za-z0-9._-]{0,119}$",
    check: is_name,
    good: ["owl2-testcases-all.rdf"],
    bad: ["", "archive/all.rdf"],
}

text_type! {
    /// The exact name that the source gives to a case, also with spaces.
    CaseName, "case name",
    rule: "at least one character, and no control characters",
    pattern: "^[^\\x00-\\x1F\\x7F-\\x9F]+$",
    check: |text| !text.is_empty() && !text.chars().any(char::is_control),
    good: ["Minus Infinity is not in owl:real", "one=two"],
    bad: ["", "a\nb"],
}

text_type! {
    /// The id of an erratum.
    ErratumId, "erratum id",
    rule: "at most 120 of A-Z a-z 0-9 . _ -, and the first is not . or -",
    pattern: "^[A-Za-z0-9_][A-Za-z0-9._-]{0,119}$",
    check: is_name,
    good: ["wrong-dl-label"],
    bad: ["", "a b"],
}

text_type! {
    /// The id of a check: the id of its case, a `/`, and a name.
    CheckId, "check id",
    rule: "the id of the case, one '/', and a name of A-Z a-z 0-9 . _ -",
    pattern: "^[A-Za-z0-9_][A-Za-z0-9._-]{0,119}/[A-Za-z0-9_][A-Za-z0-9._-]{0,119}$",
    check: |text| text.split_once('/').is_some_and(|(case, name)| is_name(case) && is_name(name)),
    good: ["WebOnt-I5.5-005/entails"],
    bad: ["", "entails", "/entails", "a/", "a/b/c", "../b"],
}

impl CheckId {
    /// The part before the `/`: the id of the case.
    #[must_use]
    pub fn case(&self) -> &str {
        self.as_str().split_once('/').map_or("", |(case, _)| case)
    }
}

text_type! {
    /// The path of a file, from the folder of the index. It can't leave it.
    SuitePath, "path",
    rule: "at most 120 of A-Z a-z 0-9 . _ - /, relative, and no part is empty or starts with . or -",
    pattern: "^(?:[A-Za-z0-9_][A-Za-z0-9._-]*)(?:/[A-Za-z0-9_][A-Za-z0-9._-]*)*$",
    check: |text| text.len() <= MAX_LENGTH && text.split('/').all(is_segment),
    good: ["index.json", "cases/a-1/premise.rdf"],
    bad: ["", "/etc/passwd", "../x", "a/../../x", "a//b", "a/", "./a", "a\\b", "C:/x", "a b"],
    longest: 120,
}

impl SuitePath {
    /// The part after the last `.` of the file name, if there is one.
    #[must_use]
    pub fn extension(&self) -> Option<&str> {
        let file = self.as_str().rsplit('/').next()?;
        file.rsplit_once('.')
            .map(|(_, extension)| extension)
            .filter(|e| !e.is_empty())
    }
}

text_type! {
    /// An absolute IRI, kept as text.
    IriText, "IRI",
    rule: "a scheme, a ':', and no space, control character or any of < > \" { } | ^ ` \\",
    pattern: "^[A-Za-z][A-Za-z0-9+.-]*:[^\\x00-\\x20<>\"{}|^`\\\\]*$",
    check: |text| {
        text.split_once(':').is_some_and(|(scheme, _)| {
            scheme.starts_with(|c: char| c.is_ascii_alphabetic())
                && scheme.bytes().all(|b| b.is_ascii_alphanumeric() || b"+.-".contains(&b))
        }) && !text.chars().any(|c| c <= ' ' || "<>\"{}|^`\\".contains(c))
    },
    good: ["http://example.org/", "urn:x", "http://example.org/caf\u{e9}#a"],
    bad: ["", "example.org", "/a", "1a:b", "http://a b", "http://a/<b>", "http://a/\\u0020"],
}

text_type! {
    /// A media type without parameters, such as `application/rdf+xml`.
    MediaType, "media type",
    rule: "two parts of small letters, digits and + . -, with one '/' between them",
    pattern: "^[a-z0-9][a-z0-9+.-]*/[a-z0-9][a-z0-9+.-]*$",
    check: |text| text.split_once('/').is_some_and(|(kind, name)| {
        [kind, name].iter().all(|part| {
            part.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
                && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"+.-".contains(&b))
        })
    }),
    good: ["application/rdf+xml", "text/turtle", "application/n-triples"],
    bad: ["", "turtle", "text/", "Text/Turtle", "text/turtle; charset=utf-8", "a/b/c"],
}

impl IriText {
    /// An IRI that is written in this crate, so nobody has to check it.
    pub(crate) fn constant(iri: &str) -> Self { Self(iri.to_owned()) }
}

impl MediaType {
    /// Whether this is N-Triples or N-Quads, which this crate reads itself.
    #[must_use]
    pub fn is_line_based_rdf(&self) -> bool {
        matches!(
            self.as_str(),
            "application/n-triples" | "application/n-quads"
        )
    }
}

text_type! {
    /// The name of a variable, without a `?` or `$`.
    VariableName, "variable name",
    rule: "letters, digits and '_', and the first is no digit",
    pattern: "^[A-Za-z_][A-Za-z0-9_]*$",
    check: |text| !text.starts_with(|c: char| c.is_ascii_digit())
        && !text.is_empty()
        && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'),
    good: ["this", "_1", "aB"],
    bad: ["", "1a", "?x", "$this", "a-b", "a b"],
}

text_type! {
    /// The name of a column in the result of a query: a variable of SPARQL,
    /// without its `?` or `$`.
    ColumnName, "column name",
    rule: "letters, digits and '_', as the name of a variable in SPARQL",
    pattern: "^[0-9A-Z_a-z\\u00C0-\\u00D6\\u00D8-\\u00F6\\u00F8-\\u02FF\\u0370-\\u037D\\u037F-\\u1FFF\\u200C\\u200D\\u2070-\\u218F\\u2C00-\\u2FEF\\u3001-\\uD7FF\\uF900-\\uFDCF\\uFDF0-\\uFFFD\\u{10000}-\\u{EFFFF}][0-9A-Z_a-z\\u00B7\\u00C0-\\u00D6\\u00D8-\\u00F6\\u00F8-\\u037D\\u037F-\\u1FFF\\u200C\\u200D\\u203F\\u2040\\u2070-\\u218F\\u2C00-\\u2FEF\\u3001-\\uD7FF\\uF900-\\uFDCF\\uFDF0-\\uFFFD\\u{10000}-\\u{EFFFF}]*$",
    check: |text| crate::rdf::is_variable_name(text),
    good: ["this", "1", "_", "aB", "größe", "a\u{B7}"],
    bad: ["", "?x", "$this", "a-b", "a b", "a.b", "\u{B7}a"],
}

text_type! {
    /// The name of a character encoding, as an XML declaration writes it.
    Encoding, "encoding",
    rule: "a letter, and then letters, digits and . _ -",
    pattern: "^[A-Za-z][A-Za-z0-9._-]*$",
    check: |text| text.starts_with(|c: char| c.is_ascii_alphabetic())
        && text.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)),
    good: ["UTF-8", "ISO-8859-1", "windows-1252"],
    bad: ["", "8859-1", "utf 8"],
}

text_type! {
    /// A SHA-256 checksum as 64 small hexadecimal digits.
    Sha256Digest, "SHA-256 checksum",
    rule: "64 digits of 0-9 a-f",
    pattern: "^[0-9a-f]{64}$",
    check: |text| text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
    good: ["e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"],
    bad: ["", "e3b0", "E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855"],
}

text_type! {
    /// A day, as `YYYY-MM-DD`.
    Date, "date",
    rule: "an existing day, written as YYYY-MM-DD",
    pattern: "^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$",
    check: is_date,
    good: ["2026-12-28", "2024-02-29"],
    bad: ["", "2026-13-01", "2026-12-32", "2026-1-2", "28-12-2026", "2026-12-28T00:00:00Z"],
}

fn is_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    let shape = bytes.len() == 10 &&
        bytes.iter().enumerate().all(|(at, b)| {
            if at == 4 || at == 7 {
                *b == b'-'
            } else {
                b.is_ascii_digit()
            }
        });
    if !shape {
        return false;
    }
    let number = |from: usize, to: usize| {
        bytes[from..to]
            .iter()
            .fold(0_u32, |sum, b| sum * 10 + u32::from(b - b'0'))
    };
    let (year, month, day) = (number(0, 4), number(5, 7), number(8, 10));
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

#[cfg(test)]
mod tests {
    use {super::*, crate::text::Examples};

    #[test]
    fn the_rules_and_the_patterns_agree() {
        SuiteId::check();
        CaseId::check();
        DocumentName::check();
        FileName::check();
        CaseName::check();
        ErratumId::check();
        CheckId::check();
        SuitePath::check();
        IriText::check();
        MediaType::check();
        Encoding::check();
        VariableName::check();
        ColumnName::check();
        Sha256Digest::check();
        Date::check();
    }

    #[test]
    fn a_day_that_does_not_exist_is_refused() {
        assert!(Date::new("2026-02-29").is_err());
        assert!(Date::new("1900-02-29").is_err());
        assert!(Date::new("2026-04-31").is_err());
    }

    #[test]
    fn a_path_has_at_most_120_characters() {
        assert!(SuitePath::new("a".repeat(120)).is_ok());
        assert!(SuitePath::new("a".repeat(121)).is_err());
    }

    #[test]
    fn the_extension_is_that_of_the_file() {
        let extension = |path: &str| {
            SuitePath::new(path).unwrap().extension().map(str::to_owned)
        };
        assert_eq!(
            extension("a.b/premise.rdf").as_deref(),
            Some("rdf")
        );
        assert_eq!(extension("a.b/premise"), None);
    }
}
