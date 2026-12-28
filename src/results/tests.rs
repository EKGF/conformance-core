//! Tests of the results of queries: the formats, the rows and the datasets.

mod dataset;
mod facts;
mod formats;
mod judging;
mod large;
mod random;
mod reduced;
mod rows;
mod spelling;
mod suites;
mod texts;

use {
    super::{
        Datatypes,
        FormatError,
        QueryResult,
        ResultFormat,
        RowRules,
        compare::RowVerdict,
        result_set::{ResultSet, blank},
    },
    crate::{
        index::ColumnName,
        rdf::{ComparisonLimit, Literal, Term, read_term},
    },
};

const LIMIT: ComparisonLimit =
    ComparisonLimit { steps: 1_000_000, facts: 100_000 };

fn read(format: ResultFormat, text: &str) -> Result<QueryResult, FormatError> {
    format.read(text.as_bytes(), LIMIT)
}

fn term(text: &str) -> Term {
    text.strip_prefix("_:")
        .map_or_else(|| read_term(text).unwrap(), blank)
}

impl ResultSet {
    /// Adds a row with the names of its columns.
    fn add(
        &mut self,
        cells: impl IntoIterator<Item = (impl AsRef<str>, Term)>,
        place: Option<u64>,
    ) -> Result<(), FormatError> {
        let cells = cells.into_iter();
        let cells: Result<Vec<_>, FormatError> = cells
            .map(|(name, value)| Ok((self.column(name.as_ref())?, value)))
            .collect();
        self.add_row(cells?, place)
    }
}

/// A result with these columns. A cell is a term of N-Triples, or empty.
fn rows(columns: &str, rows: &[&[&str]]) -> ResultSet {
    let columns: Vec<String> =
        columns.split_whitespace().map(str::to_owned).collect();
    let mut set = ResultSet::new(columns.clone(), LIMIT).unwrap();
    for (place, row) in (1..).zip(rows) {
        assert_eq!(row.len(), columns.len());
        let cells = columns
            .iter()
            .zip(*row)
            .filter(|(_, cell)| !cell.is_empty())
            .map(|(name, cell)| (name.clone(), term(cell)));
        set.add(cells, Some(place)).unwrap();
    }
    set
}

/// Whether both have the same columns and rows, without a look at the numbers
/// of the rows.
fn same(left: &ResultSet, right: &ResultSet) -> RowVerdict {
    left.compare(right, &RowRules::default(), LIMIT)
}

const SAME: RowVerdict = RowVerdict::Same { other_spelling: false };

fn assert_reads(format: ResultFormat, text: &str, expected: &ResultSet) {
    let QueryResult::Rows(given) = read(format, text).unwrap() else {
        panic!("no rows in {text}")
    };
    assert_eq!(same(expected, &given), SAME, "{text}");
}

fn rules(ordered: bool, reduced: bool, calculated: &[&str]) -> RowRules {
    let calculated: Vec<ColumnName> = calculated
        .iter()
        .map(|name| name.parse().unwrap())
        .collect();
    RowRules {
        ordered,
        reduced,
        calculated,
        datatypes: Datatypes::Known,
    }
}

fn is_same(verdict: &RowVerdict) -> bool {
    matches!(verdict, RowVerdict::Same { .. })
}

fn string(text: &str) -> Term { Literal::string(text).into() }
