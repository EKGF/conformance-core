//! Answers of a product, and what they are worth.

mod answer;
mod grade;

#[cfg(test)]
mod tests;

pub use {
    answer::{Answer, ProductError, ProductErrorKind, Task},
    grade::{ErratumAnswer, Failure, Grade},
};
