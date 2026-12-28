//! A result as facts, in the W3C's own words for the results of its tests.

use {
    super::{FormatError, QueryResult, result_set::ResultSet},
    crate::{
        index::IriText,
        rdf::{
            BlankLabel,
            ComparisonLimit,
            Fact,
            FactSet,
            Literal,
            LiteralKind,
            Term,
        },
    },
    std::collections::HashMap,
};

const TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const INTEGER: &str = "http://www.w3.org/2001/XMLSchema#integer";
const BOOLEAN: &str = "http://www.w3.org/2001/XMLSchema#boolean";
const WORDS: &str = "http://www.w3.org/2001/sw/DataAccess/tests/result-set#";

/// A word of the vocabulary.
fn word(name: &str) -> IriText { IriText::constant(&format!("{WORDS}{name}")) }

fn node(label: String) -> BlankLabel { BlankLabel::made(label) }

/// The facts for the names of the columns.
pub(crate) fn head_facts(
    columns: impl IntoIterator<Item = impl Into<String>>,
) -> Vec<Fact> {
    let result = || node("#result".to_owned());
    let kind = Fact::new(
        result(),
        IriText::constant(TYPE),
        word("ResultSet"),
    );
    let columns = columns.into_iter().map(|name| {
        Fact::new(
            result(),
            word("resultVariable"),
            Literal::string(name),
        )
    });
    std::iter::once(kind).chain(columns).collect()
}

/// The facts for a row. The first row has the number 1.
pub(crate) fn row_facts(
    number: usize,
    cells: impl IntoIterator<Item = (impl Into<String>, Term)>,
) -> Vec<Fact> {
    let row = || node(format!("#row{number}"));
    let place = Literal::made(number.to_string(), IriText::constant(INTEGER));
    let mut facts = vec![
        Fact::new(
            node("#result".to_owned()),
            word("solution"),
            row(),
        ),
        Fact::new(row(), word("index"), place),
    ];
    for (column, (name, value)) in cells.into_iter().enumerate() {
        let cell = || node(format!("#row{number}c{column}"));
        facts.push(Fact::new(row(), word("binding"), cell()));
        facts.push(Fact::new(
            cell(),
            word("variable"),
            Literal::string(name),
        ));
        facts.push(Fact::new(cell(), word("value"), value));
    }
    facts
}

/// The facts around each node that nobody has asked for yet.
struct Around<'f>(HashMap<&'f Term, Vec<(&'f str, &'f Term)>>);

impl<'f> Around<'f> {
    fn new(facts: &'f FactSet) -> Result<Self, FormatError> {
        let mut all: HashMap<_, Vec<_>> = HashMap::new();
        for fact in facts.iter() {
            let known = match (&fact.predicate, &fact.graph) {
                (Term::Iri(iri), None) if iri.as_str() == TYPE => Some("type"),
                (Term::Iri(iri), None) => iri.as_str().strip_prefix(WORDS),
                _ => None,
            };
            let Some(name) = known else {
                return Err(FormatError::Wrong(format!(
                    "this fact has no place in a result: {fact}"
                )));
            };
            all.entry(&fact.subject)
                .or_default()
                .push((name, &fact.object));
        }
        Ok(Self(all))
    }

    /// The one node that is a result.
    fn result(&self) -> Result<&'f Term, FormatError> {
        let kind = Term::Iri(word("ResultSet"));
        let is_result = |facts: &[(&str, &Term)]| {
            facts
                .iter()
                .any(|(name, object)| *name == "type" && **object == kind)
        };
        let mut sets = self.0.iter().filter(|(_, facts)| is_result(facts));
        match (sets.next(), sets.count()) {
            (Some((set, _)), 0) => Ok(set),
            (first, more) => {
                Err(FormatError::Wrong(format!(
                    "there must be 1 node of the type rs:ResultSet, not {}",
                    usize::from(first.is_some()) + more
                )))
            },
        }
    }

    /// The facts around a node, which may only have these words. Each node has
    /// one place in a result, so nobody asks for it again.
    fn take<const N: usize>(
        &mut self,
        node: &'f Term,
        words: [&str; N],
    ) -> Result<[Vec<&'f Term>; N], FormatError> {
        let mut found = [const { Vec::new() }; N];
        for (name, object) in self.0.remove(node).unwrap_or_default() {
            let Some(at) = words.iter().position(|word| *word == name) else {
                return Err(FormatError::Wrong(format!(
                    "{node} can't have rs:{name}"
                )));
            };
            found[at].push(object);
        }
        Ok(found)
    }

    /// Every fact must have been asked for.
    fn is_empty(&self) -> Result<(), FormatError> {
        // Always the same node in the message.
        self.0.keys().min().map_or(Ok(()), |node| {
            Err(FormatError::Wrong(format!(
                "the facts about {node} belong to no row of the result"
            )))
        })
    }
}

fn one<'f>(
    subject: &Term,
    word: &str,
    found: &[&'f Term],
) -> Result<&'f Term, FormatError> {
    match found {
        [one] => Ok(one),
        _ => {
            Err(FormatError::Wrong(format!(
                "{subject} needs one rs:{word}, not {}",
                found.len()
            )))
        },
    }
}

fn string(term: &Term) -> Result<String, FormatError> {
    match term {
        Term::Literal(literal) if *literal.kind() == LiteralKind::String => {
            Ok(literal.lexical().to_owned())
        },
        _ => Err(FormatError::Wrong(format!("{term} is no name"))),
    }
}

/// The text of a literal with this datatype.
fn typed<'t>(term: &'t Term, datatype: &str) -> Option<&'t str> {
    match term {
        Term::Literal(literal) => {
            matches!(literal.kind(), LiteralKind::Typed(iri) if iri.as_str() == datatype)
                .then(|| literal.lexical())
        },
        _ => None,
    }
}

impl QueryResult {
    /// Reads a result out of facts. The rows are in the order of their
    /// numbers.
    pub(crate) fn from_facts(
        facts: &FactSet,
        limit: ComparisonLimit,
    ) -> Result<Self, FormatError> {
        let mut around = Around::new(facts)?;
        let set = around.result()?;
        let [kinds, head, rows, answers] = around.take(set, [
            "type",
            "resultVariable",
            "solution",
            "boolean",
        ])?;
        one(set, "type", &kinds)?;
        if !answers.is_empty() {
            let answer = typed(one(set, "boolean", &answers)?, BOOLEAN);
            return match answer {
                Some(text @ ("true" | "false" | "1" | "0"))
                    if head.is_empty() && rows.is_empty() =>
                {
                    around.is_empty()?;
                    Ok(Self::Boolean(matches!(text, "true" | "1")))
                },
                _ => {
                    Err(FormatError::wrong(
                        "rs:boolean needs an xsd:boolean, and no rows beside \
                         it",
                    ))
                },
            };
        }
        let head = head.into_iter().map(string).collect::<Result<Vec<_>, _>>();
        let mut result = ResultSet::new(head?, limit)?;
        for row in rows {
            let [cells, places] = around.take(row, ["binding", "index"])?;
            let place = match &places[..] {
                [] => None,
                found => Some(place(one(row, "index", found)?)?),
            };
            let cells = cells.into_iter().map(|cell| {
                let [name, value] = around.take(cell, ["variable", "value"])?;
                let name = string(one(cell, "variable", &name)?)?;
                let value = one(cell, "value", &value)?.clone();
                Ok((result.column(&name)?, value))
            });
            let cells: Result<Vec<_>, FormatError> = cells.collect();
            result.add_row(cells?, place)?;
        }
        around.is_empty()?;
        result.sort();
        Ok(Self::Rows(result))
    }
}

/// The number of a row.
fn place(number: &Term) -> Result<u64, FormatError> {
    let place = typed(number, INTEGER).and_then(|text| text.parse().ok());
    place.ok_or_else(|| {
        FormatError::Wrong(format!("{number} is no number of a row"))
    })
}

impl ResultSet {
    /// Whether each row has a number of its own, as a product must give them.
    pub(super) fn is_numbered(&self) -> bool {
        self.rows().first().is_none_or(|row| row.place.is_some()) &&
            self.rows().is_sorted_by(|a, b| a.place < b.place)
    }
}
