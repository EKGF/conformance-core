//! Facts: terms, a strict reader for N-Triples and N-Quads, and comparison.
//!
//! This is enough to judge the answers of a product and no more. It reads
//! RDF 1.1, and triple terms, directions and versions of RDF 1.2.

mod chars;
mod colours;
mod error;
mod fact_set;
mod goal;
mod join;
mod limit;
mod lines;
mod literal;
mod parser;
mod reader;
mod renaming;
mod shapes;
mod term;
mod write;

#[cfg(test)]
mod compare_tests;
#[cfg(test)]
mod reader_tests;
#[cfg(test)]
mod renaming_tests;
#[cfg(test)]
mod term_tests;

pub(crate) use {chars::is_variable_name, reader::read_term};
pub use {
    error::{ReadError, ReadErrorKind, TermError},
    fact_set::{Comparison, FactSet},
    goal::{GoalResult, GoalSearch},
    limit::{ComparisonError, ComparisonLimit},
    literal::{Direction, LanguageTag, Literal, LiteralKind},
    reader::{FactReader, FactSyntax, RdfVersion, TermPlaces},
    term::{BlankLabel, Fact, Term, TripleTerm},
};
