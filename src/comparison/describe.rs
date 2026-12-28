//! Facts for people.

use {
    crate::rdf::Fact,
    std::fmt::{self, Display, Formatter},
};

/// The most facts that are named in a message.
const SHOWN: usize = 10;

/// Some facts, with a word about them. Long lists are cut.
pub(crate) struct Described<'f> {
    pub(crate) what:  &'static str,
    pub(crate) facts: &'f [Fact],
}

impl Described<'_> {
    /// What a comparison found.
    pub(crate) fn difference(missing: &[Fact], extra: &[Fact]) -> String {
        format!(
            "{}\n{}",
            Described { what: "missing", facts: missing },
            Described { what: "extra", facts: extra }
        )
    }
}

impl Display for Described<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{} facts {}", self.facts.len(), self.what)?;
        for fact in self.facts.iter().take(SHOWN) {
            write!(f, "\n  {fact}")?;
        }
        if self.facts.len() > SHOWN {
            write!(f, "\n  and {} more", self.facts.len() - SHOWN)?;
        }
        Ok(())
    }
}
