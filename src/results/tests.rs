//! Tests of the results of queries: the formats, the rows and the datasets.

mod dataset;
mod formats;
mod random;
mod rows;
mod suites;

use {
    super::{
        FormatError,
        QueryResult,
        ResultFormat,
        RowRules,
        compare::RowVerdict,
        result_set::{ResultSet, blank},
    },
    crate::rdf::{ComparisonLimit, Literal, Term, read_term},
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

fn string(text: &str) -> Term { Literal::string(text).into() }
