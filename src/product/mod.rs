//! The place where a product plugs in.

mod adapter;
mod facts;
mod input;
mod judged;
mod prepare;
mod question;
mod statement;
mod statement_look;

#[cfg(test)]
mod tests;

pub use {
    adapter::{Product, ProductIdentity, Reply},
    facts::{FactSink, SinkError},
    input::{ImportedInput, Input},
    question::{Asked, Question},
    statement::{GraphInput, ServiceInput, StatementInput},
};
pub(crate) use {
    judged::{Judged, Sent},
    prepare::{Prepared, prepare},
};
