//! Suites: an index with its documents, in a folder or inside a crate.

mod error;
mod open;
mod reader;
mod source;

#[cfg(test)]
mod tests;

pub use {
    error::SuiteError,
    open::Suite,
    reader::DocumentReader,
    source::EmbeddedFiles,
};
