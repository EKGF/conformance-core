//! Rows for people.

use {
    super::result_set::Row,
    std::fmt::{self, Display, Formatter},
};

/// The most rows that are named in a message.
const SHOWN: usize = 10;

/// Some rows and how often each is meant, with a word about them.
pub(super) struct Rows<'r> {
    pub(super) what: &'static str,
    pub(super) rows: Vec<(&'r Row, usize)>,
}

impl Display for Rows<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let all: usize = self.rows.iter().map(|(_, times)| times).sum();
        write!(f, "{all} rows {}", self.what)?;
        for (row, times) in self.rows.iter().take(SHOWN) {
            write!(f, "\n ")?;
            for (column, value) in &row.cells {
                write!(f, " ?{column} = {value}")?;
            }
            if row.cells.is_empty() {
                write!(f, " (no value)")?;
            }
            if *times > 1 {
                write!(f, " ({times} times)")?;
            }
        }
        if self.rows.len() > SHOWN {
            write!(f, "\n  and {} more", self.rows.len() - SHOWN)?;
        }
        Ok(())
    }
}
