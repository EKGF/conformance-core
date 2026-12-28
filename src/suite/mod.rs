//! Suites: an index with its documents, in a folder or inside a crate.

mod error;
mod open;
mod reader;
mod source;

#[cfg(test)]
mod tests;

pub use error::SuiteError;
pub use open::Suite;
pub use reader::DocumentReader;
pub use source::EmbeddedFiles;
