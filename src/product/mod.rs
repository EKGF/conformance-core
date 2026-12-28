//! The place where a product plugs in.

mod adapter;
mod facts;
mod input;
mod question;

#[cfg(test)]
mod tests;

pub use adapter::{Product, ProductIdentity, Reply};
pub(crate) use facts::Judged;
pub use facts::{FactSink, SinkError};
pub use input::{ImportedInput, Input};
pub use question::{Asked, Question};
pub(crate) use question::{Prepared, prepare};
