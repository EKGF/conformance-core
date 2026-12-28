//! A validation report, and the part of it that counts.

use {
    super::{ResultError, path::PathWriter},
    crate::{
        index::IriText,
        rdf::{BlankLabel, Fact, FactSet, Literal, LiteralKind, Term},
    },
    std::collections::{HashMap, HashSet},
};

const TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const REPORT: &str = "http://www.w3.org/ns/shacl#ValidationReport";
const CONFORMS: &str = "http://www.w3.org/ns/shacl#conforms";
const DISALLOWS: &str = "http://www.w3.org/ns/shacl#conformanceDisallows";
const RESULT: &str = "http://www.w3.org/ns/shacl#result";
const PATH: &str = "http://www.w3.org/ns/shacl#resultPath";
const MESSAGE: &str = "http://www.w3.org/ns/shacl#resultMessage";
const CONSTRAINT: &str = "http://www.w3.org/ns/shacl#sourceConstraint";
/// What is compared of a result as it is.
const KEPT: [&str; 6] = [
    "http://www.w3.org/ns/shacl#focusNode",
    "http://www.w3.org/ns/shacl#resultSeverity",
    "http://www.w3.org/ns/shacl#sourceConstraintComponent",
    "http://www.w3.org/ns/shacl#sourceShape",
    "http://www.w3.org/ns/shacl#value",
    CONSTRAINT,
];
const BOOLEAN: &str = "http://www.w3.org/2001/XMLSchema#boolean";

/// The facts of the default graph by their subject.
#[derive(Debug)]
pub(super) struct Facts<'f>(HashMap<&'f Term, Vec<(&'f str, &'f Term)>>);

impl<'f> Facts<'f> {
    fn new(facts: &'f FactSet) -> Self {
        let mut by_subject: HashMap<_, Vec<_>> = HashMap::new();
        for fact in facts.iter().filter(|fact| fact.graph.is_none()) {
            if let Term::Iri(predicate) = &fact.predicate {
                by_subject
                    .entry(&fact.subject)
                    .or_default()
                    .push((predicate.as_str(), &fact.object));
            }
        }
        Self(by_subject)
    }

    pub(super) fn values<'a>(
        &'a self,
        subject: &Term,
        predicate: &'a str,
    ) -> impl Iterator<Item = &'f Term> + use<'a, 'f> {
        self.0
            .get(subject)
            .into_iter()
            .flatten()
            .filter(move |(name, _)| *name == predicate)
            .map(|(_, object)| *object)
    }

    /// The value, if there is exactly one.
    pub(super) fn one(
        &self,
        subject: &Term,
        predicate: &str,
    ) -> Option<&'f Term> {
        let mut values = self.values(subject, predicate);
        values.next().filter(|_| values.next().is_none())
    }
}

/// A validation report.
#[derive(Debug)]
pub(super) struct Report<'f> {
    facts:               Facts<'f>,
    root:                &'f Term,
    pub(super) conforms: bool,
}

/// What counts besides the fixed properties. The expected report says it.
#[derive(Debug)]
pub(super) struct Counted<'f> {
    messages:  HashSet<&'f Term>,
    disallows: bool,
}

impl<'f> Report<'f> {
    pub(super) fn new(facts: &'f FactSet) -> Result<Self, ResultError> {
        let facts = Facts::new(facts);
        let is_report = |(predicate, object): &(&str, &Term)| {
            *predicate == TYPE &&
                matches!(object, Term::Iri(iri) if iri.as_str() == REPORT)
        };
        let mut roots = facts
            .0
            .iter()
            .filter(|(_, about)| about.iter().any(is_report));
        let root = match (roots.next(), roots.count()) {
            (Some((root, _)), 0) => *root,
            (first, more) => {
                return Err(ResultError::Reports(
                    usize::from(first.is_some()) + more,
                ));
            },
        };
        let conforms = facts
            .one(root, CONFORMS)
            .and_then(Self::boolean)
            .ok_or(ResultError::Conforms)?;
        Ok(Self { facts, root, conforms })
    }

    fn boolean(term: &Term) -> Option<bool> {
        let Term::Literal(literal) = term else {
            return None;
        };
        match (literal.kind(), literal.lexical()) {
            (LiteralKind::Typed(datatype), text)
                if datatype.as_str() == BOOLEAN =>
            {
                match text {
                    "true" | "1" => Some(true),
                    "false" | "0" => Some(false),
                    _ => None,
                }
            },
            _ => None,
        }
    }

    pub(super) fn counted(&self) -> Counted<'f> {
        Counted {
            messages:  self
                .facts
                .values(self.root, RESULT)
                .flat_map(|result| self.facts.values(result, MESSAGE))
                .collect(),
            disallows: self.facts.values(self.root, DISALLOWS).next().is_some(),
        }
    }

    /// The part that counts. Each result gets a node of its own, so the same
    /// result twice is two results.
    ///
    /// With `identity`, the facts are for a comparison together with the input,
    /// where a blank node is a certain node. A constraint is left out of that,
    /// because products copy it.
    pub(super) fn view(
        &self,
        counted: &Counted<'_>,
        identity: bool,
    ) -> Result<Vec<Fact>, ResultError> {
        let root = Term::from(BlankLabel::made("#report".to_owned()));
        let conforms = Literal::typed(
            if self.conforms { "true" } else { "false" },
            IriText::constant(BOOLEAN),
        );
        let mut view: Vec<Fact> = conforms
            .into_iter()
            .map(|value| {
                Fact::new(root.clone(), IriText::constant(CONFORMS), value)
            })
            .collect();
        if counted.disallows {
            view.extend(
                self.facts.values(self.root, DISALLOWS).map(|value| {
                    Fact::new(
                        root.clone(),
                        IriText::constant(DISALLOWS),
                        value.clone(),
                    )
                }),
            );
        }
        let mut results: Vec<_> =
            self.facts.values(self.root, RESULT).collect();
        // Only so that messages are the same each time.
        results.sort_unstable();
        let mut paths = PathWriter::new(&self.facts);
        for (at, result) in results.into_iter().enumerate() {
            if matches!(result, Term::Literal(_) | Term::Triple(_)) {
                return Err(ResultError::NoResult(result.clone()));
            }
            let node = Term::from(BlankLabel::made(format!("#result-{at}")));
            let mut add = |predicate: &str, value: Term| {
                view.push(Fact::new(
                    node.clone(),
                    IriText::constant(predicate),
                    value,
                ));
            };
            for predicate in KEPT {
                for value in self.facts.values(result, predicate) {
                    let any = identity &&
                        predicate == CONSTRAINT &&
                        matches!(value, Term::Blank(_));
                    add(
                        predicate,
                        if any {
                            IriText::constant("urn:conformance:constraint")
                                .into()
                        } else {
                            value.clone()
                        },
                    );
                }
            }
            for value in self.facts.values(result, PATH) {
                let value = match value {
                    Term::Iri(_) => value.clone(),
                    _ => Literal::string(paths.write(value)?).into(),
                };
                add(PATH, value);
            }
            let messages = self.facts.values(result, MESSAGE);
            for message in messages.filter(|m| counted.messages.contains(m)) {
                add(MESSAGE, message.clone());
            }
            view.push(Fact::new(
                root.clone(),
                IriText::constant(RESULT),
                node,
            ));
        }
        Ok(view)
    }
}
