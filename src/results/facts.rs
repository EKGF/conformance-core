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
    std::collections::{BTreeMap, HashMap},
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

/// The facts around each node.
struct Around<'f>(HashMap<&'f Term, BTreeMap<&'f str, Vec<&'f Term>>>);

impl<'f> Around<'f> {
    fn new(facts: &'f FactSet) -> Result<Self, FormatError> {
        let mut all = HashMap::new();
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
            let words: &mut BTreeMap<_, Vec<_>> =
                all.entry(&fact.subject).or_default();
            words.entry(name).or_default().push(&fact.object);
        }
        Ok(Self(all))
    }

    fn all(&self, subject: &Term, word: &str) -> &[&'f Term] {
        self.0
            .get(subject)
            .and_then(|words| words.get(word))
            .map_or(&[], Vec::as_slice)
    }

    fn most_one(
        &self,
        subject: &Term,
        word: &str,
    ) -> Result<Option<&'f Term>, FormatError> {
        match self.all(subject, word) {
            [] => Ok(None),
            [one] => Ok(Some(one)),
            _ => {
                Err(FormatError::Wrong(format!(
                    "{subject} has more than one rs:{word}"
                )))
            },
        }
    }

    fn one(&self, subject: &Term, word: &str) -> Result<&'f Term, FormatError> {
        self.most_one(subject, word)?.ok_or_else(|| {
            FormatError::Wrong(format!("{subject} has no rs:{word}"))
        })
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
        let around = Around::new(facts)?;
        let kind = Term::Iri(word("ResultSet"));
        let sets: Vec<&Term> = around
            .0
            .keys()
            .copied()
            .filter(|node| around.all(node, "type").contains(&&kind))
            .collect();
        let [set] = sets[..] else {
            return Err(FormatError::Wrong(format!(
                "there must be 1 node of the type rs:ResultSet, not {}",
                sets.len()
            )));
        };
        let rows = around.all(set, "solution");
        if let Some(answer) = around.most_one(set, "boolean")? {
            let head = around.all(set, "resultVariable");
            return match typed(answer, BOOLEAN) {
                Some(text @ ("true" | "false" | "1" | "0"))
                    if head.is_empty() && rows.is_empty() =>
                {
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
        let head = around.all(set, "resultVariable").iter();
        let head = head.map(|name| string(name)).collect::<Result<Vec<_>, _>>();
        let mut result = ResultSet::new(head?, limit)?;
        for row in rows {
            let mut cells = Vec::new();
            for cell in around.all(row, "binding") {
                let name = string(around.one(cell, "variable")?)?;
                cells.push((name, around.one(cell, "value")?.clone()));
            }
            let place = match around.most_one(row, "index")? {
                None => None,
                Some(number) => {
                    let place = typed(number, INTEGER);
                    Some(place.and_then(|n| n.parse().ok()).ok_or_else(
                        || {
                            FormatError::Wrong(format!(
                                "{number} is no number of a row"
                            ))
                        },
                    )?)
                },
            };
            result.add(cells, place)?;
        }
        result.sort();
        Ok(Self::Rows(result))
    }
}

impl ResultSet {
    /// Whether each row has a number of its own, as a product must give them.
    pub(super) fn is_numbered(&self) -> bool {
        self.rows().first().is_none_or(|row| row.place.is_some()) &&
            self.rows().is_sorted_by(|a, b| a.place < b.place)
    }
}
