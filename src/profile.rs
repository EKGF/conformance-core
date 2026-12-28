//! Names of profiles.
//!
//! This module is the one place that will be connected to the crate
//! `conformance-profiles`. That crate has the list of all names; until it is
//! there, a [`ProfileToken`] only checks how a name is written, not whether
//! the name exists.

use crate::text::text_type;

/// The start of the address of every profile without an address of the W3C.
/// The permanent address is not decided yet. It is only here.
const PROFILE_BASE: &str = "https://w3id.org/conformance-profiles/";

/// The start of the names that reports need and EARL does not have.
/// The permanent address is not decided yet. It is only here.
pub(crate) const REPORT_TERMS: &str = "https://w3id.org/conformance-profiles/terms#";

text_type! {
    /// The short name of a profile, such as `owl2-rl`.
    ///
    /// A semantics, such as `owl2-direct-semantics`, is named the same way.
    ProfileToken, "profile name",
    rule: "small letters and digits, in groups divided by one '-' or '.'",
    pattern: "^[a-z0-9]+([.-][a-z0-9]+)*$",
    check: |text| text
        .split(['-', '.'])
        .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())),
    good: ["owl2-rl", "compat-owlrl-7.6.2-rdfs", "n3"],
    bad: ["", "OWL2-RL", "owl2--rl", "-rl", "rl-", "owl2 rl", "owl2_rl"],
}

impl ProfileToken {
    /// The address of the profile, for reports.
    #[must_use]
    pub fn iri(&self) -> String {
        format!("{PROFILE_BASE}{self}")
    }
}

#[cfg(test)]
mod tests {
    use super::ProfileToken;
    use crate::text::Examples;

    #[test]
    fn the_rule_and_the_pattern_agree() {
        ProfileToken::check();
    }
}
