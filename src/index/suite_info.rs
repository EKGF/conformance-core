//! Where a suite comes from.

use {
    super::{Date, FileName, IriText, Sha256Digest, SuiteId},
    serde::{Deserialize, Serialize},
};

/// Where a suite comes from and under which licence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SuiteInfo {
    /// The id of the suite.
    pub id:        SuiteId,
    /// A title for people.
    pub title:     String,
    /// Where the cases come from. For a draft: the address of one version.
    pub source:    IriText,
    /// The day on which the source was copied; null for own cases.
    #[serde(deserialize_with = "super::nullable")]
    #[cfg_attr(test, schemars(with = "super::nullable::Nullable<Date>"))]
    pub retrieved: Option<Date>,
    /// The licence of the cases.
    pub licence:   IriText,
    /// The official file that the cases were taken from, if there is one.
    #[serde(deserialize_with = "super::nullable")]
    #[cfg_attr(test, schemars(with = "super::nullable::Nullable<Archive>"))]
    pub archive:   Option<Archive>,
}

/// The official file that the cases of a suite were taken from.
///
/// Only its name and checksum are here. A reader of the suite never opens it,
/// because it need not be in the package of the suite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Archive {
    /// The name of the file.
    pub file:   FileName,
    /// The checksum of the file.
    pub sha256: Sha256Digest,
}
