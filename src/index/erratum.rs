//! Mistakes in official checks.

use {
    super::{ErratumId, IriText},
    serde::{Deserialize, Serialize},
};

/// A mistake in an official check. The official file stays as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Erratum {
    /// The id, which checks refer to.
    pub id:        ErratumId,
    /// What sort of mistake it is.
    pub class:     ErratumClass,
    /// Why the check is wrong.
    pub reason:    String,
    /// The text that shows it.
    pub reference: IriText,
}

/// What sort of mistake an erratum is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ErratumClass {
    /// The label says something that is not true for the documents.
    WrongLabel,
    /// The file has a mistake.
    WrongFile,
    /// The question isn't complete: the source doesn't have a file that the
    /// answer depends on.
    MissingInput,
    /// The syntax can't express what the check asks for.
    LimitOfSyntax,
}
