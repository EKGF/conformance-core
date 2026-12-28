//! Names of profiles, and what the crate `conformance-profiles` knows about
//! them.
//!
//! A suite can name a profile that the crate doesn't have: a draft, which it
//! has only with the feature `drafts`, or a newer one. So a name in an index is
//! a [`ProfileToken`], which checks only how the name is written. Ask
//! [`ProfileToken::resolve`] for the [`Profile`] with its address and
//! relations.

pub use conformance_profiles::Profile;
use {
    crate::text::text_type,
    std::fmt::{self, Display, Formatter},
};

/// The names that reports need and EARL does not have start with the address
/// of the list of profiles and this.
const REPORT_TERMS: &str = "terms#";

/// The start of the names that reports need and EARL does not have.
pub(crate) fn report_terms() -> String {
    format!("{}{REPORT_TERMS}", Profile::BASE)
}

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
    /// The profile with this name.
    ///
    /// # Errors
    /// When this version of the list does not have it.
    pub fn resolve(&self) -> Result<Profile, UnlistedProfile> {
        Profile::from_token(self.as_str())
            .map_err(|_| UnlistedProfile { token: self.clone() })
    }
}

impl From<Profile> for ProfileToken {
    fn from(profile: Profile) -> Self {
        // A test checks that this holds for every profile in the list.
        Self(profile.token().to_owned())
    }
}

/// A profile that the list of profiles does not have.
///
/// That is no mistake in itself: the checks run and count. But nobody has
/// looked whether the name is right, and a report has no address for it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UnlistedProfile {
    /// The name.
    pub token: ProfileToken,
}

impl Display for UnlistedProfile {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let token = &self.token;
        write!(
            f,
            "the list of profiles does not have \"{token}\""
        )?;
        if cfg!(feature = "drafts") {
            f.write_str(": the name is wrong, or newer than the list")
        } else {
            f.write_str(
                ": the name is wrong, newer than the list, or a draft \
                 (feature `drafts`)",
            )
        }
    }
}

impl std::error::Error for UnlistedProfile {}

#[cfg(test)]
mod tests {
    use {
        super::{Profile, ProfileToken},
        crate::text::Examples,
        conformance_profiles::Stability,
    };

    #[test]
    fn the_rule_and_the_pattern_agree() { ProfileToken::check(); }

    #[test]
    fn every_profile_has_a_name_that_a_suite_can_have() {
        for profile in Profile::all() {
            let token = ProfileToken::from(*profile);
            assert_eq!(
                ProfileToken::new(profile.token()),
                Ok(token.clone())
            );
            assert_eq!(token.resolve(), Ok(*profile));
        }
    }

    #[test]
    fn a_profile_that_is_not_listed_is_named() {
        let token = ProfileToken::new("rdfs99").unwrap();
        let error = token.resolve().unwrap_err();
        assert_eq!(error.token, token);
        assert!(error.to_string().contains("rdfs99"), "{error}");
    }

    #[test]
    fn drafts_are_listed_only_with_the_feature() {
        let mut all = Profile::all().iter();
        let has_drafts =
            all.any(|profile| profile.stability() == Stability::Draft);
        assert_eq!(has_drafts, cfg!(feature = "drafts"));
        let hint = ProfileToken::new("x").unwrap().resolve().unwrap_err();
        assert_eq!(
            hint.to_string().contains("feature `drafts`"),
            !has_drafts
        );
    }
}
