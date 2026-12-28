//! Terms and facts.

use crate::index::IriText;

/// One fact: a triple, or a triple in a named graph.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fact {
    /// What the fact is about.
    pub subject:   Term,
    /// The property.
    pub predicate: Term,
    /// The value.
    pub object:    Term,
    /// The graph, or none for the default graph.
    pub graph:     Option<Term>,
}

impl Fact {
    /// The terms of the fact, in order.
    pub fn terms(&self) -> impl Iterator<Item = &Term> {
        [&self.subject, &self.predicate, &self.object]
            .into_iter()
            .chain(&self.graph)
    }

    /// Whether a blank node occurs anywhere in the fact.
    #[must_use]
    pub fn has_blank(&self) -> bool { self.terms().any(Term::has_blank) }
}

/// A term of a fact.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Term {
    /// An IRI.
    Iri(IriText),
    /// A blank node. Its label means something only inside its document.
    Blank(BlankLabel),
    /// A literal.
    Literal(Literal),
    /// A triple as a term, from RDF 1.2.
    Triple(Box<TripleTerm>),
}

impl Term {
    /// Whether the term is or contains a blank node.
    #[must_use]
    pub fn has_blank(&self) -> bool {
        match self {
            Self::Blank(_) => true,
            Self::Iri(_) | Self::Literal(_) => false,
            Self::Triple(triple) => triple.terms().any(Self::has_blank),
        }
    }

    /// Calls `see` for each blank node in the term.
    pub(crate) fn for_each_blank<'t>(
        &'t self,
        see: &mut impl FnMut(&'t BlankLabel),
    ) {
        match self {
            Self::Blank(label) => see(label),
            Self::Iri(_) | Self::Literal(_) => {},
            Self::Triple(triple) => {
                triple.terms().for_each(|term| term.for_each_blank(see));
            },
        }
    }
}

/// A triple as a term.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TripleTerm {
    /// The subject.
    pub subject:   Term,
    /// The predicate.
    pub predicate: Term,
    /// The object.
    pub object:    Term,
}

impl TripleTerm {
    /// The three terms, in order.
    pub fn terms(&self) -> impl Iterator<Item = &Term> {
        [&self.subject, &self.predicate, &self.object].into_iter()
    }
}

/// The label of a blank node, without `_:`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlankLabel(String);

impl BlankLabel {
    pub(super) fn from_checked(label: &str) -> Self { Self(label.to_owned()) }

    /// The label.
    #[must_use]
    pub fn as_str(&self) -> &str { &self.0 }
}

/// A literal, with its text exactly as written.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Literal {
    /// The text.
    pub lexical: String,
    /// The datatype or language.
    pub kind:    LiteralKind,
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
    /// Checks a tag: groups of 1 to 8 letters and digits, the first only of
    /// letters.
    pub(super) fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('-');
        let first = parts.next()?;
        let good = (1..=8).contains(&first.len()) &&
            first.bytes().all(|b| b.is_ascii_alphabetic()) &&
            parts.all(|part| {
                (1..=8).contains(&part.len()) &&
                    part.bytes().all(|b| b.is_ascii_alphanumeric())
            });
        good.then(|| Self(text.to_owned()))
    }

    /// The tag as it was written.
    #[must_use]
    pub fn as_str(&self) -> &str { &self.0 }

    fn folded(&self) -> impl Iterator<Item = u8> {
        self.0.bytes().map(|b| b.to_ascii_lowercase())
    }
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
