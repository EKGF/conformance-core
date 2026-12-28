#![doc = include_str!("../README.md")]

mod text;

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

pub use libtest_mimic::Arguments;
pub use text::ValueError;
