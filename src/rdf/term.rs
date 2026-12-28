//! Terms and facts.

use {
    super::{
        Literal,
        TermError,
        chars::{continues_label, starts_label},
    },
    crate::{index::IriText, text::ValueError},
    std::str::FromStr,
};

/// One fact: a triple, or a triple in a named graph.
///
/// Any term may stand in any place, because rules can give such facts. The
/// terms themselves are always right: each of them checks what it gets.
///
/// ```
/// use conformance_core::{
///     index::IriText,
///     rdf::{BlankLabel, Fact, LanguageTag, Literal, TripleTerm},
/// };
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let name = Literal::in_language("chat", LanguageTag::new("fr")?);
/// let fact = Fact::new(
///     BlankLabel::new("cat")?,
///     IriText::new("urn:example:name")?,
///     name,
/// );
/// assert_eq!(
///     fact.to_string(),
///     "_:cat <urn:example:name> \"chat\"@fr ."
/// );
///
/// let says = IriText::new("urn:example:says")?;
/// let said = TripleTerm::new(
///     fact.subject,
///     fact.predicate,
///     Literal::string("Tom"),
/// )?;
/// let fact = Fact::new(BlankLabel::new("tom")?, says, said);
/// let line =
///     "_:tom <urn:example:says> <<( _:cat <urn:example:name> \"Tom\" )>> .";
/// assert_eq!(fact.to_string(), line);
/// # Ok(())
/// # }
/// ```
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
    /// A fact in the default graph.
    pub fn new(
        subject: impl Into<Term>,
        predicate: impl Into<Term>,
        object: impl Into<Term>,
    ) -> Self {
        Self {
            subject:   subject.into(),
            predicate: predicate.into(),
            object:    object.into(),
            graph:     None,
        }
    }

    /// The same fact with each of its terms changed.
    pub(super) fn map(&self, change: impl Fn(&Term) -> Term) -> Self {
        Self {
            subject:   change(&self.subject),
            predicate: change(&self.predicate),
            object:    change(&self.object),
            graph:     self.graph.as_ref().map(change),
        }
    }

    /// The same fact with other labels for its blank nodes.
    pub(crate) fn relabel(
        &self,
        label: &impl Fn(&BlankLabel) -> BlankLabel,
    ) -> Self {
        self.map(|term| term.relabel(label))
    }

    /// The same fact in a named graph.
    #[must_use]
    pub fn in_graph(self, graph: impl Into<Term>) -> Self {
        Self { graph: Some(graph.into()), ..self }
    }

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

    pub(crate) fn relabel(
        &self,
        label: &impl Fn(&BlankLabel) -> BlankLabel,
    ) -> Self {
        match self {
            Self::Blank(old) => Self::Blank(label(old)),
            Self::Triple(triple) => {
                triple.map(|term| term.relabel(label)).into()
            },
            Self::Iri(_) | Self::Literal(_) => self.clone(),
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

impl From<IriText> for Term {
    fn from(iri: IriText) -> Self { Self::Iri(iri) }
}

impl From<BlankLabel> for Term {
    fn from(label: BlankLabel) -> Self { Self::Blank(label) }
}

impl From<Literal> for Term {
    fn from(literal: Literal) -> Self { Self::Literal(literal) }
}

impl From<TripleTerm> for Term {
    fn from(triple: TripleTerm) -> Self { Self::Triple(Box::new(triple)) }
}

/// A triple as a term, from RDF 1.2.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TripleTerm {
    subject:   Term,
    predicate: Term,
    object:    Term,
    /// How many triple terms are inside each other here, with this one.
    depth:     usize,
}

impl TripleTerm {
    /// The deepest nesting. Every use of a term goes through all its levels,
    /// so there has to be an end.
    pub const MAX_DEPTH: usize = 64;

    /// A triple of three terms. As in a [`Fact`], any term may stand in any
    /// place.
    ///
    /// # Errors
    /// When more than [`Self::MAX_DEPTH`] triple terms are inside each other.
    pub fn new(
        subject: impl Into<Term>,
        predicate: impl Into<Term>,
        object: impl Into<Term>,
    ) -> Result<Self, TermError> {
        let (subject, predicate, object) =
            (subject.into(), predicate.into(), object.into());
        let inside = [&subject, &predicate, &object].map(|term| {
            match term {
                Term::Triple(triple) => triple.depth,
                _ => 0,
            }
        });
        let depth = 1 + inside.into_iter().max().unwrap_or_default();
        if depth > Self::MAX_DEPTH {
            return Err(TermError::TooDeep { limit: Self::MAX_DEPTH });
        }
        Ok(Self { subject, predicate, object, depth })
    }

    /// The subject.
    #[must_use]
    pub const fn subject(&self) -> &Term { &self.subject }

    /// The predicate.
    #[must_use]
    pub const fn predicate(&self) -> &Term { &self.predicate }

    /// The object.
    #[must_use]
    pub const fn object(&self) -> &Term { &self.object }

    /// The three terms, in order.
    pub fn terms(&self) -> impl Iterator<Item = &Term> {
        [&self.subject, &self.predicate, &self.object].into_iter()
    }

    /// The same triple with each of its terms changed. `change` must not make
    /// the nesting deeper.
    pub(super) fn map(&self, change: impl Fn(&Term) -> Term) -> Self {
        Self {
            subject:   change(&self.subject),
            predicate: change(&self.predicate),
            object:    change(&self.object),
            depth:     self.depth,
        }
    }
}

/// The label of a blank node, without `_:`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlankLabel(String);

impl BlankLabel {
    /// Checks a label. It is the rule of RDF 1.2: letters, digits and `_`, and
    /// after the first character also `-` and `.`, but no `.` at the end.
    ///
    /// # Errors
    /// When the text breaks the rule. RDF 1.1 also allows a `:`, but then not
    /// every reader can read the label.
    pub fn new(label: impl Into<String>) -> Result<Self, ValueError> {
        let label = label.into();
        let good = label.starts_with(|c| starts_label(c, false)) &&
            label.chars().all(|c| continues_label(c, false)) &&
            !label.ends_with('.');
        if good {
            Ok(Self(label))
        } else {
            Err(ValueError::new(
                "blank node label",
                label,
                "letters, digits and '_', inside also '-' and '.', without \
                 '_:' in front",
            ))
        }
    }

    /// A label that a reader has checked. In RDF 1.1 it can have a `:`.
    pub(super) fn from_checked(label: &str) -> Self { Self(label.to_owned()) }

    /// A label for a node that this crate makes. With a `#` in front it differs
    /// from all labels of documents and products.
    pub(crate) const fn made(label: String) -> Self { Self(label) }

    /// The label.
    #[must_use]
    pub fn as_str(&self) -> &str { &self.0 }
}

impl FromStr for BlankLabel {
    type Err = ValueError;

    fn from_str(label: &str) -> Result<Self, Self::Err> { Self::new(label) }
}
