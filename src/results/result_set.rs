//! Rows.

use {
    super::FormatError,
    crate::rdf::{BlankLabel, ComparisonError, ComparisonLimit, Term},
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
    /// The names in their alphabetical order, each once.
    columns: Vec<String>,
    rows:    Vec<Row>,
    cells:   usize,
    most:    usize,
}

/// A column, by its place in the alphabetical order. So the length of a name
/// costs nothing for each value.
pub(super) type Column = usize;

/// One row: the value of each column that has one, in the order of the columns.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Row {
    pub(super) cells: Vec<(Column, Term)>,
    /// The number of the row, if the file gives one. Rows with the same number
    /// may change places.
    pub(super) place: Option<u64>,
}

impl ResultSet {
    pub(super) fn new(
        columns: impl IntoIterator<Item = String>,
        limit: ComparisonLimit,
    ) -> Result<Self, FormatError> {
        let mut columns: Vec<String> = columns.into_iter().collect();
        if columns.len() > limit.facts {
            return Err(ComparisonError::Facts { limit: limit.facts }.into());
        }
        columns.sort_unstable();
        let mut pairs = columns.windows(2);
        if let Some([twice, _]) = pairs.find(|pair| pair[0] == pair[1]) {
            return Err(FormatError::Wrong(format!(
                "the column {twice:?} is there twice"
            )));
        }
        Ok(Self {
            columns,
            rows: Vec::new(),
            cells: 0,
            most: limit.facts,
        })
    }

    /// The column with this name.
    pub(super) fn column(&self, name: &str) -> Result<Column, FormatError> {
        self.columns
            .binary_search_by(|column| column.as_str().cmp(name))
            .map_err(|_| {
                FormatError::Wrong(format!(
                    "a row has the column {name:?}, which is not in the head"
                ))
            })
    }

    /// Adds a row at the end.
    pub(super) fn add_row(
        &mut self,
        mut cells: Vec<(Column, Term)>,
        place: Option<u64>,
    ) -> Result<(), FormatError> {
        cells.sort_by_key(|(column, _)| *column);
        if let Some(twice) =
            cells.windows(2).find(|pair| pair[0].0 == pair[1].0)
        {
            return Err(FormatError::Wrong(format!(
                "a row has two values for {:?}",
                self.columns[twice[0].0]
            )));
        }
        // A row without a value takes memory too.
        self.cells += cells.len().max(1);
        if self.cells > self.most {
            return Err(ComparisonError::Facts { limit: self.most }.into());
        }
        cells.shrink_to_fit();
        self.rows.push(Row { cells, place });
        Ok(())
    }

    pub(super) fn columns(&self) -> &[String] { &self.columns }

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
        let changed: Vec<bool> = self
            .columns
            .iter()
            .map(|name| columns.iter().any(|column| column.as_ref() == name))
            .collect();
        for row in &mut result.rows {
            for (column, value) in &mut row.cells {
                if changed[*column] {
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
