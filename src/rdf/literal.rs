//! Literals.

use {
    super::TermError,
    crate::{index::IriText, text::ValueError},
    std::str::FromStr,
};

const XSD_STRING: &str = "http://www.w3.org/2001/XMLSchema#string";
const LANG_STRING: &str =
    "http://www.w3.org/1999/02/22-rdf-syntax-ns#langString";
const DIR_LANG_STRING: &str =
    "http://www.w3.org/1999/02/22-rdf-syntax-ns#dirLangString";

/// A literal, with its text exactly as written.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Literal {
    lexical: String,
    kind:    LiteralKind,
}

impl Literal {
    /// A plain text: the datatype is `xsd:string`.
    pub fn string(lexical: impl Into<String>) -> Self {
        Self {
            lexical: lexical.into(),
            kind:    LiteralKind::String,
        }
    }

    /// A value with a datatype. Nobody checks here whether the text fits the
    /// datatype, because a suite can ask about just that.
    ///
    /// # Errors
    /// For `rdf:langString` and `rdf:dirLangString`: such a literal needs a
    /// language.
    pub fn typed(
        lexical: impl Into<String>,
        datatype: IriText,
    ) -> Result<Self, TermError> {
        let kind = match datatype.as_str() {
            XSD_STRING => LiteralKind::String,
            LANG_STRING | DIR_LANG_STRING => {
                return Err(TermError::LanguageMissing(datatype));
            },
            _ => LiteralKind::Typed(datatype),
        };
        Ok(Self { lexical: lexical.into(), kind })
    }

    /// A value that this crate makes, with a datatype that needs no language.
    pub(crate) const fn made(lexical: String, datatype: IriText) -> Self {
        Self { lexical, kind: LiteralKind::Typed(datatype) }
    }

    /// A text in a language.
    pub fn in_language(lexical: impl Into<String>, tag: LanguageTag) -> Self {
        let kind = LiteralKind::Language { tag, direction: None };
        Self { lexical: lexical.into(), kind }
    }

    /// A text in a language with a direction, from RDF 1.2.
    pub fn with_direction(
        lexical: impl Into<String>,
        tag: LanguageTag,
        direction: Direction,
    ) -> Self {
        let kind = LiteralKind::Language { tag, direction: Some(direction) };
        Self { lexical: lexical.into(), kind }
    }

    /// The text.
    #[must_use]
    pub fn lexical(&self) -> &str { &self.lexical }

    /// The datatype or language.
    #[must_use]
    pub const fn kind(&self) -> &LiteralKind { &self.kind }
}

/// The datatype or language of a literal.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LiteralKind {
    /// `xsd:string`, written with or without its datatype.
    String,
    /// Another datatype.
    Typed(IriText),
    /// A text in a language.
    Language {
        /// The language. Capitals don't count when tags are compared.
        tag:       LanguageTag,
        /// The direction of the text, from RDF 1.2.
        direction: Option<Direction>,
    },
}

/// A language tag. It keeps its spelling, but capitals don't count when tags
/// are compared.
#[derive(Debug, Clone)]
pub struct LanguageTag(String);

impl LanguageTag {
    /// Checks a tag: groups of 1 to 8 letters and digits with a `-` between
    /// them, the first only of letters. A direction is no part of it.
    ///
    /// # Errors
    /// When the text breaks the rule.
    pub fn new(tag: impl Into<String>) -> Result<Self, ValueError> {
        let tag = tag.into();
        let mut parts = tag.split('-');
        let first = parts.next().unwrap_or_default();
        let good = (1..=8).contains(&first.len()) &&
            first.bytes().all(|b| b.is_ascii_alphabetic()) &&
            parts.all(|part| {
                (1..=8).contains(&part.len()) &&
                    part.bytes().all(|b| b.is_ascii_alphanumeric())
            });
        if good {
            Ok(Self(tag))
        } else {
            Err(ValueError::new(
                "language tag",
                tag,
                "groups of 1 to 8 letters and digits with '-' between them, \
                 the first only of letters",
            ))
        }
    }

    /// The tag as it was written.
    #[must_use]
    pub fn as_str(&self) -> &str { &self.0 }

    fn folded(&self) -> impl Iterator<Item = u8> {
        self.0.bytes().map(|b| b.to_ascii_lowercase())
    }
}

impl FromStr for LanguageTag {
    type Err = ValueError;

    fn from_str(tag: &str) -> Result<Self, Self::Err> { Self::new(tag) }
}

impl PartialEq for LanguageTag {
    fn eq(&self, other: &Self) -> bool { self.0.eq_ignore_ascii_case(&other.0) }
}

impl Eq for LanguageTag {}

impl PartialOrd for LanguageTag {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for LanguageTag {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.folded().cmp(other.folded())
    }
}

impl std::hash::Hash for LanguageTag {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.folded().for_each(|b| state.write_u8(b));
        state.write_u8(0xff);
    }
}

/// The direction of a text, from RDF 1.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Direction {
    /// `ltr`
    LeftToRight,
    /// `rtl`
    RightToLeft,
}
