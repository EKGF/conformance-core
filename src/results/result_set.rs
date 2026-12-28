//! Rows.

use {
    super::FormatError,
    crate::rdf::{BlankLabel, ComparisonError, ComparisonLimit, Term},
    std::collections::{BTreeMap, BTreeSet},
};

/// The result of `SELECT` or `ASK`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum QueryResult {
    Rows(ResultSet),
    Boolean(bool),
}

/// The rows of a result, in their order, with the names of their columns.
///
/// The order of the columns is not kept, because it never counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResultSet {
    columns: BTreeSet<String>,
    rows:    Vec<Row>,
    cells:   usize,
    most:    usize,
}

/// One row: the value of each column that has one.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Row {
    pub(super) cells: BTreeMap<String, Term>,
    /// The number of the row, if the file gives one. Rows with the same number
    /// may change places.
    pub(super) place: Option<u64>,
}

impl ResultSet {
    pub(super) fn new(
        columns: impl IntoIterator<Item = String>,
        limit: ComparisonLimit,
    ) -> Result<Self, FormatError> {
        let mut set = BTreeSet::new();
        for column in columns {
            if set.contains(&column) {
                return Err(FormatError::Wrong(format!(
                    "the column {column:?} is there twice"
                )));
            }
            set.insert(column);
        }
        Ok(Self {
            columns: set,
            rows:    Vec::new(),
            cells:   0,
            most:    limit.facts,
        })
    }

    /// Adds a row at the end.
    pub(super) fn add(
        &mut self,
        cells: impl IntoIterator<Item = (String, Term)>,
        place: Option<u64>,
    ) -> Result<(), FormatError> {
        let mut row = Row { cells: BTreeMap::new(), place };
        for (column, value) in cells {
            if !self.columns.contains(&column) {
                return Err(FormatError::Wrong(format!(
                    "a row has the column {column:?}, which is not in the head"
                )));
            }
            if row.cells.contains_key(&column) {
                return Err(FormatError::Wrong(format!(
                    "a row has two values for {column:?}"
                )));
            }
            row.cells.insert(column, value);
        }
        // A row without a value takes memory too.
        self.cells += row.cells.len().max(1);
        if self.cells > self.most {
            return Err(ComparisonError::Facts { limit: self.most }.into());
        }
        self.rows.push(row);
        Ok(())
    }

    pub(super) const fn columns(&self) -> &BTreeSet<String> { &self.columns }

    pub(super) fn rows(&self) -> &[Row] { &self.rows }

    /// Gives each row a number, in the order that they have.
    pub(super) fn number(&mut self) {
        for (place, row) in (1..).zip(&mut self.rows) {
            row.place = Some(place);
        }
    }

    /// Puts the rows in the order of their numbers.
    pub(super) fn sort(&mut self) { self.rows.sort_by_key(|row| row.place); }

    /// The same rows with each value of some columns changed.
    pub(super) fn map(
        &self,
        columns: &[impl AsRef<str>],
        change: impl Fn(&Term) -> Term,
    ) -> Self {
        let mut result = self.clone();
        for row in &mut result.rows {
            for column in columns {
                if let Some(value) = row.cells.get_mut(column.as_ref()) {
                    *value = change(value);
                }
            }
        }
        result
    }
}

/// The label of a blank node in a result. Results may have labels that RDF
/// doesn't allow, and only their identity counts.
pub(super) fn blank(label: &str) -> Term {
    BlankLabel::made(format!("#{label}")).into()
}
