//! Results of queries: rows, or yes or no. Small readers for the four formats
//! of the W3C, and when two results are the same. `docs/reports.md` has the
//! rules.
//!
//! What a product writes is input from outside. So each reader has limits, and
//! says what is wrong instead of guessing.

mod columns;
mod compare;
mod counted;
mod csv;
mod dataset;
mod describe;
mod duration;
mod error;
mod expectation;
mod facts;
mod format;
mod json;
mod json_term;
mod markup;
mod markup_text;
mod moment;
mod number;
mod result_set;
mod tsv;
mod tsv_term;
mod value;
mod xml;

#[cfg(test)]
mod tests;

pub(crate) use {
    compare::RowRules,
    dataset::ExpectedDataset,
    error::FormatError,
    expectation::{Expectation, Finding, Given, StatementAnswer},
    facts::{head_facts, row_facts},
    format::ResultFormat,
    result_set::QueryResult,
    value::Datatypes,
};
