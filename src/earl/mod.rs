//! Reports in EARL, the vocabulary of the W3C for test results.

mod report;
mod turtle;

pub(crate) use report::EarlReport;

#[cfg(test)]
mod tests;
