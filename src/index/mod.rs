//! The index of a suite: which documents and checks there are.
//!
//! `index.json` is the contract between this crate, the suites and tools in
//! other languages. `docs/index-format.md` describes it in words and
//! `schema/index-1.schema.json` describes it for other languages.

mod case;
mod check;
mod check_record;
mod document;
mod erratum;
mod error;
mod file;
mod format;
mod nullable;
mod suite_info;
mod validate;
mod values;

#[cfg(test)]
mod tests;

use nullable::nullable;

pub use case::{Case, Origin};
pub use check::{Check, CheckKind, CheckQuestion, DocumentChoice};
pub use document::{Conversion, Document, Import};
pub use erratum::{Erratum, ErratumClass};
pub use error::{IndexError, Mistake};
pub use file::Index;
pub use format::FormatVersion;
pub use suite_info::{Archive, SuiteInfo};
pub use values::{
    CaseId, CheckId, Date, DocumentName, Encoding, ErratumId, IriText, MediaType, Sha256Digest,
    SuiteId, SuitePath,
};
