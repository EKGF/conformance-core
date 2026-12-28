//! A result, and the input that it belongs to.

use crate::rdf::{
    Comparison,
    ComparisonError,
    ComparisonLimit,
    Fact,
    FactSet,
    Term,
};

/// The graph with the data that a product read.
const DATA: &str = "urn:conformance:data";
/// The graph with the shapes or rules, when they are another document.
const SHAPES: &str = "urn:conformance:shapes";

/// A result in the default graph, and maybe the input in graphs of its own. A
/// blank node is the same in all of them.
#[derive(Debug)]
pub(super) struct Parts {
    pub(super) result: FactSet,
    data:              FactSet,
    shapes:            FactSet,
}

impl Parts {
    pub(super) fn new(limit: ComparisonLimit) -> Self {
        Self {
            result: FactSet::new(limit),
            data:   FactSet::new(limit),
            shapes: FactSet::new(limit),
        }
    }

    pub(super) fn insert(&mut self, fact: Fact) -> Result<(), ComparisonError> {
        let set = match &fact.graph {
            Some(Term::Iri(name)) if name.as_str() == DATA => &mut self.data,
            Some(Term::Iri(name)) if name.as_str() == SHAPES => {
                &mut self.shapes
            },
            _ => &mut self.result,
        };
        set.insert(fact)
    }

    /// Whether the input is here. The suite has it only when it matters which
    /// blank node of the input is in the result.
    pub(super) fn has_input(&self) -> bool {
        !(self.data.is_empty() && self.shapes.is_empty())
    }

    /// The input, with some facts of the result. `like` says whether the shapes
    /// are a document of their own.
    fn input(
        &self,
        like: &Self,
        with: Vec<Fact>,
        limit: ComparisonLimit,
    ) -> Result<FactSet, ComparisonError> {
        let mut all = FactSet::new(limit);
        let shapes = self
            .shapes
            .iter()
            .filter(|_| !like.shapes.is_empty())
            .cloned();
        self.data
            .iter()
            .cloned()
            .chain(shapes)
            .chain(with)
            .try_for_each(|fact| all.insert(fact))?;
        Ok(all)
    }

    /// Whether both results are about the same blank nodes of the input. None
    /// when that can't be known, and why.
    pub(super) fn is_about_the_same(
        &self,
        given: &Self,
        views: [Vec<Fact>; 2],
        limit: ComparisonLimit,
    ) -> Result<bool, String> {
        if !given.has_input() {
            return Err("the product did not give its input back".to_owned());
        }
        // The input is there twice while the result is compared with it.
        let limit =
            ComparisonLimit { facts: limit.facts.saturating_mul(3), ..limit };
        let [expected, actual] = views;
        let same = |left: Vec<Fact>, right: Vec<Fact>| {
            let left = self.input(self, left, limit)?;
            left.compare(&given.input(self, right, limit)?)
                .map(|result| result == Comparison::Same)
        };
        let input = same(Vec::new(), Vec::new());
        if !input.map_err(|error| error.to_string())? {
            return Err(
                "the product gave back another input than that of the suite"
                    .to_owned(),
            );
        }
        same(expected, actual).map_err(|error| error.to_string())
    }
}
