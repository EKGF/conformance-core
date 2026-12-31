//! The command `conformance`: tests a product that runs as a process, without
//! any Rust.
//!
//! `docs/python.md` explains how to use it.

mod arguments;
mod ask;
mod compare;
mod error;
mod list;
mod main;
mod message;
mod run;

pub use main::main;
