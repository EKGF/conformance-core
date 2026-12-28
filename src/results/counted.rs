//! Rows that are counted.
//!
//! Rows without a blank node are counted. The others become facts around a
//! node for each different row, so that the search for equal blank nodes of
//! `rdf` finds one mapping for the whole result.

use {
    super::{
        compare::RowCounts,
        result_set::{Column, Row},
    },
    crate::{
        index::IriText,
        rdf::{
            BlankLabel,
            ComparisonError,
            ComparisonLimit,
            Fact,
            FactSet,
            Literal,
            Term,
        },
    },
    std::collections::{BTreeMap, HashMap},
};

/// The label of the node for a row starts with this. Labels of a result start
/// with a `#`, so none can meet it.
const ROW: &str = "!row/";

/// A row, and the group of places that it is in. All rows are in one group
/// when the order doesn't count.
type Key<'r> = (usize, &'r Row);

/// Rows by their group and their values.
type Ground<'r> = HashMap<(usize, &'r [(Column, Term)]), (&'r Row, usize)>;

/// The different rows of one result, and how often each is there.
pub(super) struct Counted<'r> {
    ground: Ground<'r>,
    blank:  Vec<(Key<'r>, usize)>,
}

/// The rows of one colour.
pub(super) struct Class<'r> {
    /// The row that is there most often is the first.
    pub(super) rows:  RowCounts<'r>,
    /// No other row has a blank node of one of these.
    pub(super) alone: bool,
}

impl<'r> Counted<'r> {
    pub(super) fn new(
        rows: &'r [Row],
        group: impl Fn(usize, &Row) -> usize,
    ) -> Self {
        let mut ground = Ground::new();
        for (at, row) in rows.iter().enumerate() {
            let entry = ground
                .entry((group(at, row), &row.cells))
                .or_insert((row, 0));
            entry.1 += 1;
        }
        let mut blank: Vec<(Key<'r>, usize)> = ground
            .extract_if(|_, (row, _)| {
                row.cells.iter().any(|(_, value)| value.has_blank())
            })
            .map(|((group, _), (row, times))| ((group, row), times))
            .collect();
        // So that messages are always the same.
        blank.sort_by(|((a, x), _), ((b, y), _)| {
            (a, &x.cells).cmp(&(b, &y.cells))
        });
        Self { ground, blank }
    }

    /// The rows with a blank node as facts. `times` says whether it counts how
    /// often each is there.
    pub(super) fn facts(
        &self,
        times: bool,
        limit: ComparisonLimit,
    ) -> Result<FactSet, ComparisonError> {
        let about =
            |name: &str| IriText::constant(&format!("urn:conformance:{name}"));
        // The rows have been counted against the limit already. Each has at
        // most three facts for one value.
        let mut facts = FactSet::new(ComparisonLimit {
            facts: limit.facts.saturating_mul(3),
            ..limit
        });
        for (number, ((group, row), often)) in self.blank.iter().enumerate() {
            let node = || BlankLabel::made(format!("{ROW}{number}"));
            let place = Literal::string(group.to_string());
            facts.insert(Fact::new(node(), about("group"), place))?;
            if times {
                let often = Literal::string(often.to_string());
                facts.insert(Fact::new(node(), about("times"), often))?;
            }
            for (column, value) in &row.cells {
                let column = Literal::string(column.to_string());
                facts.insert(Fact::new(node(), column, value.clone()))?;
            }
        }
        Ok(facts)
    }

    /// The rows that these facts are about.
    pub(super) fn rows_of(&self, facts: &[Fact]) -> RowCounts<'r> {
        let mut numbers: Vec<usize> = facts
            .iter()
            .filter_map(|fact| {
                match &fact.subject {
                    Term::Blank(label) => {
                        label.as_str().strip_prefix(ROW)?.parse().ok()
                    },
                    _ => None,
                }
            })
            .collect();
        numbers.sort_unstable();
        numbers.dedup();
        let row =
            |number: usize| (self.blank[number].0.1, self.blank[number].1);
        numbers.into_iter().map(row).collect()
    }

    /// The rows without a blank node that are here more often than there.
    /// `reduced` is for the expected rows: then once is enough.
    pub(super) fn surplus(&self, other: &Self, reduced: bool) -> RowCounts<'r> {
        let mut rows: RowCounts<'r> = self
            .ground
            .iter()
            .filter_map(|(key, &(row, times))| {
                let there = other.ground.get(key).map_or(0, |(_, n)| *n);
                let times = if reduced { 1 } else { times };
                Some((row, times.checked_sub(there).filter(|n| *n > 0)?))
            })
            .collect();
        rows.sort_by_key(|(row, _)| &row.cells);
        rows
    }

    /// The rows with a blank node by the colour of the node that stands for
    /// them in the facts.
    pub(super) fn classes(
        &self,
        colours: &HashMap<BlankLabel, usize>,
    ) -> BTreeMap<usize, Class<'r>> {
        // The number of the only row that has the node, or none when there are
        // more.
        let mut owners: HashMap<&BlankLabel, Option<usize>> = HashMap::new();
        for (number, ((_, row), _)) in self.blank.iter().enumerate() {
            for (_, value) in &row.cells {
                value.for_each_blank(&mut |label| {
                    let owner = owners.entry(label).or_insert(Some(number));
                    if *owner != Some(number) {
                        *owner = None;
                    }
                });
            }
        }
        let mut classes: BTreeMap<usize, Class<'r>> = BTreeMap::new();
        for (number, ((_, row), times)) in self.blank.iter().enumerate() {
            let label = BlankLabel::made(format!("{ROW}{number}"));
            let Some(&colour) = colours.get(&label) else {
                continue;
            };
            let class = classes
                .entry(colour)
                .or_insert(Class { rows: Vec::new(), alone: true });
            class.rows.push((row, *times));
            for (_, value) in &row.cells {
                value.for_each_blank(&mut |label| {
                    class.alone &= owners.get(label) == Some(&Some(number));
                });
            }
        }
        for class in classes.values_mut() {
            class
                .rows
                .sort_by_key(|(_, times)| std::cmp::Reverse(*times));
        }
        classes
    }
}
