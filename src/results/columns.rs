//! Which columns a result has.

use super::result_set::ResultSet;

impl ResultSet {
    /// How the columns of a given result differ from these. None when both
    /// have the same names, in any order.
    pub(super) fn other_columns(&self, given: &Self) -> Option<String> {
        if self.columns() == given.columns() {
            return None;
        }
        let only = |what: &str, a: &Self, b: &Self| {
            let names: Vec<String> = a
                .columns()
                .iter()
                .filter(|name| b.columns().binary_search(name).is_err())
                .map(|name| format!("?{name}"))
                .collect();
            (!names.is_empty())
                .then(|| format!("{what} columns: {}", names.join(", ")))
        };
        let parts = [only("missing", self, given), only("extra", given, self)];
        Some(parts.into_iter().flatten().collect::<Vec<_>>().join("\n"))
    }
}
