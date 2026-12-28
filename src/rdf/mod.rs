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
mod parser;
mod reader;
mod term;
mod write;

#[cfg(test)]
mod compare_tests;
#[cfg(test)]
mod reader_tests;

pub use {
    error::{ReadError, ReadErrorKind},
    fact_set::{Comparison, FactSet},
    goal::{GoalResult, GoalSearch},
    limit::{ComparisonError, ComparisonLimit},
    reader::{FactReader, FactSyntax, RdfVersion, TermPlaces},
    term::{
        BlankLabel,
        Direction,
        Fact,
        LanguageTag,
        Literal,
        LiteralKind,
        Term,
        TripleTerm,
    },
};
