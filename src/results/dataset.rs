//! The dataset that an update must give.
//!
//! The suite can say it with one document for each graph. Such documents can't
//! say that two graphs share a blank node, so each has a mapping of its own.
//! A document with more graphs has one mapping for all of them.

use {
    crate::{
        index::IriText,
        rdf::{
            BlankLabel,
            Comparison,
            ComparisonError,
            ComparisonLimit,
            Fact,
            FactSet,
            Term,
        },
    },
    std::collections::HashSet,
};

/// The graph of a fact. The label of a graph without a name says nothing, so
/// all of those are one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Graph {
    Default,
    Named(Term),
    Blank,
}

impl Graph {
    fn of(fact: &Fact) -> Self {
        match &fact.graph {
            None => Self::Default,
            Some(name) if name.has_blank() => Self::Blank,
            Some(name) => Self::Named(name.clone()),
        }
    }
}

/// Graphs that belong together, because one document has them.
#[derive(Debug)]
struct Part {
    graphs: HashSet<Graph>,
    facts:  FactSet,
}

/// The right dataset. A named graph without a fact doesn't count.
#[derive(Debug)]
pub(crate) struct ExpectedDataset {
    parts:     Vec<Part>,
    documents: usize,
    limit:     ComparisonLimit,
}

impl ExpectedDataset {
    pub(crate) const fn new(limit: ComparisonLimit) -> Self {
        Self { parts: Vec::new(), documents: 0, limit }
    }

    /// Adds a document. Its facts without a graph belong to `graph`.
    pub(crate) fn add(
        &mut self,
        graph: Option<&IriText>,
        facts: FactSet,
    ) -> Result<(), ComparisonError> {
        self.documents += 1;
        let number = self.documents;
        // Blank nodes of two documents are never the same.
        let label = |old: &BlankLabel| {
            BlankLabel::made(format!("#{number}/{}", old.as_str()))
        };
        let mut part = Part {
            graphs: HashSet::new(),
            facts:  FactSet::new(self.limit),
        };
        for fact in facts {
            let mut fact = fact.relabel(&label);
            if fact.graph.is_none() {
                fact.graph = graph.cloned().map(Term::Iri);
            }
            part.graphs.insert(Graph::of(&fact));
            part.facts.insert(fact)?;
        }
        let same = |other: &mut Part| !other.graphs.is_disjoint(&part.graphs);
        let others: Vec<Part> = self.parts.extract_if(.., same).collect();
        for other in others {
            part.graphs.extend(other.graphs);
            for fact in other.facts {
                part.facts.insert(fact)?;
            }
        }
        self.parts.push(part);
        Ok(())
    }

    /// Compares the dataset of a product with this one, graph by graph. A
    /// graph that can't be compared in time doesn't hide a difference in
    /// another one.
    pub(crate) fn compare(
        &self,
        given: FactSet,
    ) -> Result<Comparison, ComparisonError> {
        let mut found: Vec<FactSet> = self
            .parts
            .iter()
            .map(|_| FactSet::new(self.limit))
            .collect();
        let (mut missing, mut extra) = (Vec::new(), Vec::new());
        for fact in given {
            let graph = Graph::of(&fact);
            match self.parts.iter().position(|p| p.graphs.contains(&graph)) {
                Some(at) => found[at].insert(fact)?,
                None => extra.push(fact),
            }
        }
        let mut unknown = None;
        for (part, found) in self.parts.iter().zip(&found) {
            match part.facts.compare(found) {
                Ok(Comparison::Same) => {},
                Ok(Comparison::Different { missing: less, extra: more }) => {
                    missing.extend(less);
                    extra.extend(more);
                },
                Err(error) => unknown = Some(error),
            }
        }
        if missing.is_empty() && extra.is_empty() {
            return unknown.map_or(Ok(Comparison::Same), Err);
        }
        missing.sort_unstable();
        extra.sort_unstable();
        Ok(Comparison::Different { missing, extra })
    }
}
