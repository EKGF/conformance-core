#![doc = include_str!("../README.md")]
#![cfg_attr(docsrs, feature(doc_cfg))]

mod comparison;
mod results;
mod text;

#[cfg(feature = "command")]
pub mod command;
mod earl;
pub mod index;
pub mod judge;
pub mod known;
pub mod process;
pub mod product;
pub mod profile;
pub mod rdf;
pub mod runner;
pub mod suite;

pub use {libtest_mimic::Arguments, text::ValueError};
