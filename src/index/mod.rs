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
mod kind;
mod nullable;
mod suite_info;
mod validate;
mod values;

#[cfg(test)]
mod tests;

use nullable::nullable;
pub use {
    case::{Case, Origin},
    check::{Check, CheckQuestion, DocumentChoice},
    document::{Conversion, Document, DocumentPart, Import},
    erratum::{Erratum, ErratumClass},
    error::{IndexError, Mistake},
    file::Index,
    format::FormatVersion,
    kind::CheckKind,
    suite_info::{Archive, SuiteInfo},
    values::{
        CaseId,
        CaseName,
        CheckId,
        Date,
        DocumentName,
        Encoding,
        ErratumId,
        FileName,
        IriText,
        MediaType,
        Sha256Digest,
        SuiteId,
        SuitePath,
    },
};
