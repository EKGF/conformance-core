//! Products in other languages, as a process that answers questions line by line.
//!
//! `docs/process-protocol.md` describes the protocol for the other side.

mod channel;
mod error;
mod files;
mod message;
mod product;
mod session;
#[cfg(test)]
mod tests;

pub use error::ProcessError;
pub use product::ProcessProduct;
