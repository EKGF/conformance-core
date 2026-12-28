//! Whether two results have the same rows.
//!
//! Rows without a blank node are counted. The others become facts around a
//! node for each different row, so that the search for equal blank nodes of
//! `rdf` finds one mapping for the whole result.

use {
    super::{
        describe::Rows,
        result_set::{ResultSet, Row},
        value,
    },
    crate::{
        index::{ColumnName, IriText},
        rdf::{
            BlankLabel,
            Comparison,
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

/// What counts in the rows of a check.
#[derive(Debug, Clone, Default)]
pub(crate) struct RowRules {
    pub(crate) ordered:    bool,
    pub(crate) reduced:    bool,
    pub(crate) calculated: Vec<ColumnName>,
}

/// What came out of a comparison of rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum RowVerdict {
    Same {
        /// A calculated value has another spelling than expected.
        other_spelling: bool,
    },
    Different(String),
    /// Nobody can say it, and why.
    NotDecided(String),
}

/// A row, and the group of places that it is in. All rows are in one group
/// when the order doesn't count.
type Key<'r> = (usize, &'r Row);

/// Rows by their group and their values.
type Ground<'r> =
    HashMap<(usize, &'r BTreeMap<String, Term>), (&'r Row, usize)>;

/// The different rows of one result, and how often each is there.
struct Counted<'r> {
    ground: Ground<'r>,
    blank:  Vec<(Key<'r>, usize)>,
}

impl<'r> Counted<'r> {
    fn new(rows: &'r [Row], group: impl Fn(usize, &Row) -> usize) -> Self {
        let mut ground = Ground::new();
        for (at, row) in rows.iter().enumerate() {
            let entry = ground
                .entry((group(at, row), &row.cells))
                .or_insert((row, 0));
            entry.1 += 1;
        }
        let mut blank: Vec<(Key<'r>, usize)> = ground
            .extract_if(|_, (row, _)| row.cells.values().any(Term::has_blank))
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
    fn facts(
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
            let node = || BlankLabel::made(format!("#row/{number}"));
            let place = Literal::string(group.to_string());
            facts.insert(Fact::new(node(), about("group"), place))?;
            if times {
                let often = Literal::string(often.to_string());
                facts.insert(Fact::new(node(), about("times"), often))?;
            }
            for (column, value) in &row.cells {
                let column = Literal::string(column.as_str());
                facts.insert(Fact::new(node(), column, value.clone()))?;
            }
        }
        Ok(facts)
    }

    /// The rows that these facts are about.
    fn rows_of(&self, facts: &[Fact]) -> Vec<(&'r Row, usize)> {
        let mut numbers: Vec<usize> = facts
            .iter()
            .filter_map(|fact| {
                match &fact.subject {
                    Term::Blank(label) => {
                        label.as_str().strip_prefix("#row/")?.parse().ok()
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
    fn surplus(&self, other: &Self, reduced: bool) -> Vec<(&'r Row, usize)> {
        let mut rows: Vec<(&Row, usize)> = self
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

    fn times(&self) -> impl Iterator<Item = usize> {
        self.blank.iter().map(|(_, times)| *times)
    }
}

impl ResultSet {
    /// Compares these rows, which are expected, with those of a product.
    pub(super) fn compare(
        &self,
        given: &Self,
        rules: &RowRules,
        limit: ComparisonLimit,
    ) -> RowVerdict {
        if let Some(how) = self.other_columns(given) {
            return RowVerdict::Different(how);
        }
        let exact = self.compare_rows(given, rules, limit);
        if rules.calculated.is_empty() ||
            !matches!(exact, Ok(RowVerdict::Different(_)))
        {
            return exact.unwrap_or_else(not_decided);
        }
        let columns: Vec<&str> =
            rules.calculated.iter().map(ColumnName::as_str).collect();
        let [wanted, found] =
            [self, given].map(|rows| rows.map(&columns, value::one_spelling));
        match wanted.compare_rows(&found, rules, limit) {
            Ok(RowVerdict::Same { .. }) => {
                RowVerdict::Same { other_spelling: true }
            },
            Ok(other) => other,
            Err(error) => not_decided(error),
        }
    }

    /// The groups of places: the number of the last row of each.
    fn groups(&self) -> Vec<usize> {
        let mut ends = Vec::new();
        let mut before = 0;
        for group in self.rows().chunk_by(|a, b| a.place == b.place) {
            before += group.len();
            ends.push(before);
        }
        ends
    }

    fn compare_rows(
        &self,
        given: &Self,
        rules: &RowRules,
        limit: ComparisonLimit,
    ) -> Result<RowVerdict, ComparisonError> {
        let ends = if rules.ordered {
            self.groups()
        } else {
            Vec::new()
        };
        let group = |at: usize, _: &Row| ends.partition_point(|end| *end <= at);
        let wanted = Counted::new(self.rows(), group);
        let found = Counted::new(given.rows(), group);
        let mut missing = wanted.surplus(&found, rules.reduced);
        let mut extra = found.surplus(&wanted, false);
        let blank = |times: bool| {
            wanted
                .facts(times, limit)?
                .compare(&found.facts(times, limit)?)
        };
        let mut result = blank(true)?;
        let mut unsure = false;
        if rules.reduced && result != Comparison::Same {
            result = blank(false)?;
            // Each different row is there. If the numbers can't fit in any
            // mapping, they are wrong; if they fit in each one, right.
            let most = |rows: &Counted<'_>| rows.times().max().unwrap_or(0);
            let least = wanted.times().min().unwrap_or(0);
            if result == Comparison::Same && most(&found) > most(&wanted) {
                let rows = found.blank.iter().map(|((_, row), n)| (*row, *n));
                extra.extend(rows.filter(|(_, n)| *n > most(&wanted)));
            }
            unsure = result == Comparison::Same && most(&found) > least;
        }
        if let Comparison::Different { missing: less, extra: more } = &result {
            missing.extend(wanted.rows_of(less));
            extra.extend(found.rows_of(more));
        }
        if !(missing.is_empty() && extra.is_empty()) {
            let order = rules.ordered && self.has_the_rows_of(given, limit)?;
            return Ok(RowVerdict::Different(format!(
                "{}{}\n{}",
                if order {
                    "the rows have another order\n"
                } else {
                    ""
                },
                Rows { what: "missing", rows: missing },
                Rows { what: "extra", rows: extra }
            )));
        }
        Ok(if unsure {
            RowVerdict::NotDecided(
                "with REDUCED, how often each row with a blank node may be \
                 there depends on the way that the nodes are matched"
                    .to_owned(),
            )
        } else {
            RowVerdict::Same { other_spelling: false }
        })
    }

    /// Whether both are the same without a look at the order.
    fn has_the_rows_of(
        &self,
        given: &Self,
        limit: ComparisonLimit,
    ) -> Result<bool, ComparisonError> {
        let rules = RowRules::default();
        let verdict = self.compare_rows(given, &rules, limit)?;
        Ok(matches!(verdict, RowVerdict::Same { .. }))
    }
}

fn not_decided(error: ComparisonError) -> RowVerdict {
    RowVerdict::NotDecided(error.to_string())
}
