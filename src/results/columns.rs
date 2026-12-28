//! Which columns a result has.

use super::result_set::ResultSet;

impl ResultSet {
    /// How the columns of a given result differ from these. None when both
    /// have the same names, in any order.
    pub(super) fn other_columns(&self, given: &Self) -> Option<String> {
        let only = |a: &Self, b: &Self| {
            a.columns()
                .difference(b.columns())
                .map(|name| format!("?{name}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let (missing, extra) = (only(self, given), only(given, self));
        match (missing.as_str(), extra.as_str()) {
            ("", "") => None,
            (missing, "") => Some(format!("missing columns: {missing}")),
            ("", extra) => Some(format!("extra columns: {extra}")),
            (missing, extra) => {
                Some(format!(
                    "missing columns: {missing}\nextra columns: {extra}"
                ))
            },
        }
    }
}
