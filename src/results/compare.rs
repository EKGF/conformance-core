//! Whether two results have the same rows.
//!
//! What is certain without a look at the blank nodes is decided first: the
//! columns, how often each row without a blank node is there, and for the
//! others everything but the names of the blank nodes. Only after that a
//! search for equal blank nodes can take too long, and then nothing is
//! decided.

use {
    super::{
        counted::Counted,
        describe::Rows,
        result_set::{ResultSet, Row},
        value::Datatypes,
    },
    crate::{
        index::ColumnName,
        rdf::{Comparison, ComparisonError, ComparisonLimit, FactSet},
    },
};

/// What counts in the rows of a check.
#[derive(Debug, Clone, Default)]
pub(crate) struct RowRules {
    pub(crate) ordered:    bool,
    pub(crate) reduced:    bool,
    pub(crate) calculated: Vec<ColumnName>,
    pub(crate) datatypes:  Datatypes,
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

impl From<ComparisonError> for RowVerdict {
    fn from(error: ComparisonError) -> Self {
        Self::NotDecided(error.to_string())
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
            matches!(exact, RowVerdict::Same { .. })
        {
            return exact;
        }
        let columns: Vec<&str> =
            rules.calculated.iter().map(ColumnName::as_str).collect();
        let [wanted, found] = [self, given].map(|rows| {
            rows.map(&columns, |term| {
                rules.datatypes.one_spelling(term)
            })
        });
        match (exact, wanted.compare_rows(&found, rules, limit)) {
            (exact, RowVerdict::Same { .. }) => {
                RowVerdict::Same {
                    other_spelling: matches!(exact, RowVerdict::Different(_)),
                }
            },
            // Rows that differ in any spelling are different.
            (_, different @ RowVerdict::Different(_)) => different,
            (RowVerdict::Different(_), other) | (other, _) => other,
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
    ) -> RowVerdict {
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
        let mut unknown = None;
        match wanted.compare_blank(&found, rules.reduced, limit) {
            Ok([less, more]) => {
                missing.extend(less);
                extra.extend(more);
            },
            Err(why) => unknown = Some(why),
        }
        if missing.is_empty() && extra.is_empty() {
            return unknown
                .unwrap_or(RowVerdict::Same { other_spelling: false });
        }
        let order = rules.ordered && self.has_the_rows_of(given, limit);
        let rows = |what, list| Rows { what, list, columns: self.columns() };
        RowVerdict::Different(format!(
            "{}{}\n{}",
            if order {
                "the rows have another order\n"
            } else {
                ""
            },
            rows("missing", missing),
            rows("extra", extra)
        ))
    }

    /// Whether both are the same without a look at the order. This is only for
    /// a message, so not to know it is no error.
    fn has_the_rows_of(&self, given: &Self, limit: ComparisonLimit) -> bool {
        let verdict = self.compare_rows(given, &RowRules::default(), limit);
        matches!(verdict, RowVerdict::Same { .. })
    }
}

/// Rows, and how often each is meant.
pub(super) type RowCounts<'r> = Vec<(&'r Row, usize)>;

impl<'r> Counted<'r> {
    /// The rows with a blank node that are missing and those that are extra,
    /// or why nobody can say it.
    fn compare_blank(
        &self,
        given: &Self,
        reduced: bool,
        limit: ComparisonLimit,
    ) -> Result<[RowCounts<'r>; 2], RowVerdict> {
        let compare = |times: bool| -> Result<_, ComparisonError> {
            let sets = [self.facts(times, limit)?, given.facts(times, limit)?];
            Ok((sets[0].compare(&sets[1])?, sets))
        };
        let named = |comparison: &Comparison| {
            match comparison {
                Comparison::Same => [Vec::new(), Vec::new()],
                Comparison::Different { missing, extra } => {
                    [self.rows_of(missing), given.rows_of(extra)]
                },
            }
        };
        if !reduced {
            return Ok(named(&compare(true)?.0));
        }
        // The same numbers are right too. If that takes too long, the rest does
        // so as well, or finds a difference.
        if matches!(compare(true), Ok((Comparison::Same, _))) {
            return Ok([Vec::new(), Vec::new()]);
        }
        match compare(false)? {
            (Comparison::Same, sets) => {
                let extra = self.too_often(given, &sets)?;
                Ok([Vec::new(), extra])
            },
            (different, _) => Ok(named(&different)),
        }
    }

    /// With REDUCED: the given rows that are there too often. Both have the
    /// same different rows.
    ///
    /// Only rows of one colour can correspond. If their numbers fit in every
    /// way to pair them, they are right; if they fit in none, wrong. When no
    /// other row has a blank node of these rows, every way is possible.
    fn too_often(
        &self,
        given: &Self,
        [wanted, found]: &[FactSet; 2],
    ) -> Result<RowCounts<'r>, RowVerdict> {
        let [wanted, found] = wanted.colours(found)?;
        let [wanted, found] = [self.classes(&wanted), given.classes(&found)];
        let mut extra = Vec::new();
        let mut unsure = false;
        for (colour, class) in &found {
            let Some(right) = wanted.get(colour) else {
                continue;
            };
            let fits =
                class.rows.iter().zip(&right.rows).all(|(a, b)| a.1 <= b.1);
            let most = class.rows.first().map_or(0, |(_, times)| *times);
            let least = right.rows.last().map_or(0, |(_, times)| *times);
            if !fits {
                extra.extend_from_slice(&class.rows);
            } else if most > least && !(class.alone && right.alone) {
                unsure = true;
            }
        }
        if extra.is_empty() && unsure {
            return Err(RowVerdict::NotDecided(
                "with REDUCED, how often each row with a blank node may be \
                 there depends on the way that the nodes are matched"
                    .to_owned(),
            ));
        }
        Ok(extra)
    }
}
