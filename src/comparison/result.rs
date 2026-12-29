//! The comparison of a result with the expected one.

use {
    super::{
        Described,
        ResultError,
        nodes,
        parts::Parts,
        report::Report,
        values::Values,
    },
    crate::rdf::{Comparison, ComparisonError, ComparisonLimit, Fact, FactSet},
};

/// What kind of result it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResultKind {
    /// A validation report.
    Report,
    /// Facts, exactly these.
    Facts,
    /// A list of nodes.
    Nodes {
        /// Whether the order counts.
        ordered:  bool,
        /// Whether literals are compared by value and datatype, and not by
        /// their text.
        by_value: bool,
    },
}

/// Takes the facts of a result, and compares them at the end.
#[derive(Debug)]
pub(crate) struct ResultComparison {
    kind:     ResultKind,
    limit:    ComparisonLimit,
    /// None when no result is right.
    expected: Option<Parts>,
    given:    Parts,
}

/// What came out of a comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Verdict {
    Same {
        /// Why it is not known whether the blank nodes of the input are the
        /// right ones, when that matters.
        unchecked: Option<String>,
    },
    /// The result differs, and how.
    Different(String),
}

impl ResultComparison {
    /// A comparison without an expected result: then no result is right.
    pub(crate) fn new(kind: ResultKind, limit: ComparisonLimit) -> Self {
        Self {
            kind,
            limit,
            expected: None,
            given: Parts::new(limit),
        }
    }

    /// Takes the expected result, and looks whether it is one of its kind. For
    /// a report, the value of `sh:conforms`.
    pub(crate) fn expect(
        &mut self,
        facts: FactSet,
    ) -> Result<Option<bool>, ResultError> {
        let mut expected = Parts::new(self.limit);
        for fact in facts {
            expected.insert(fact)?;
        }
        self.views(&expected, &expected, false)?;
        let conforms = self.conforms(&expected);
        self.expected = Some(expected);
        conforms
    }

    /// Takes a fact of the product.
    pub(crate) fn see(&mut self, fact: Fact) -> Result<(), ComparisonError> {
        self.given.insert(fact)
    }

    /// The value of `sh:conforms` in the report of the product. None for other
    /// results.
    pub(crate) fn given_conforms(&self) -> Result<Option<bool>, ResultError> {
        self.conforms(&self.given)
    }

    fn conforms(&self, parts: &Parts) -> Result<Option<bool>, ResultError> {
        if self.kind == ResultKind::Report {
            Report::new(&parts.result).map(|report| Some(report.conforms))
        } else {
            Ok(None)
        }
    }

    /// The part of both results that counts: first the expected one.
    fn views(
        &self,
        expected: &Parts,
        given: &Parts,
        identity: bool,
    ) -> Result<[Vec<Fact>; 2], ResultError> {
        let results = [&expected.result, &given.result];
        match self.kind {
            ResultKind::Report => {
                let [expected, given] = results.map(Report::new);
                let expected = expected?;
                let counted = expected.counted();
                Ok([
                    expected.view(&counted, identity)?,
                    given?.view(&counted, identity)?,
                ])
            },
            ResultKind::Facts => {
                Ok(results.map(|facts| facts.iter().cloned().collect()))
            },
            ResultKind::Nodes { ordered, by_value } => {
                let mut values = by_value.then(Values::default);
                let [expected, given] = results
                    .map(|facts| nodes::view(facts, ordered, values.as_mut()));
                Ok([expected?, given?])
            },
        }
    }

    pub(crate) fn compare(&self) -> Result<Verdict, ResultError> {
        let Some(expected) = &self.expected else {
            return Ok(Verdict::Different(
                "there is a result, but the right answer is that it can't be \
                 used"
                    .to_owned(),
            ));
        };
        let views = self.views(expected, &self.given, false)?;
        let [wanted, found] = views.map(|view| self.set(view));
        if let Comparison::Different { missing, extra } =
            wanted?.compare(&found?)?
        {
            return Ok(Verdict::Different(Described::difference(
                &missing, &extra,
            )));
        }
        if !expected.has_input() {
            return Ok(Verdict::Same { unchecked: None });
        }
        let views = self.views(expected, &self.given, true)?;
        Ok(
            match expected.is_about_the_same(&self.given, views, self.limit) {
                Ok(true) => Verdict::Same { unchecked: None },
                Ok(false) => {
                    Verdict::Different(
                        "it has another blank node of the input than the \
                         expected one"
                            .to_owned(),
                    )
                },
                Err(why) => Verdict::Same { unchecked: Some(why) },
            },
        )
    }

    /// A view can have a few facts more than the result.
    fn set(&self, facts: Vec<Fact>) -> Result<FactSet, ComparisonError> {
        let mut set = FactSet::new(ComparisonLimit {
            facts: self.limit.facts.saturating_mul(2),
            ..self.limit
        });
        facts.into_iter().try_for_each(|fact| set.insert(fact))?;
        Ok(set)
    }
}
