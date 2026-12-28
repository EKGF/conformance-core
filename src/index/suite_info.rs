//! Where a suite comes from.

use super::{Date, IriText, Sha256Digest, SuiteId, SuitePath};
use serde::{Deserialize, Serialize};

/// Where a suite comes from and under which licence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SuiteInfo {
    /// The id of the suite.
    pub id: SuiteId,
    /// A title for people.
    pub title: String,
    /// Where the cases come from. For a draft: the address of one version.
    pub source: IriText,
    /// The day on which the source was copied; null for own cases.
    #[serde(deserialize_with = "super::nullable")]
    #[cfg_attr(test, schemars(with = "super::nullable::Nullable<Date>"))]
    pub retrieved: Option<Date>,
    /// The licence of the cases.
    pub licence: IriText,
    /// The official file that the cases were taken from, if there is one.
    #[serde(deserialize_with = "super::nullable")]
    #[cfg_attr(test, schemars(with = "super::nullable::Nullable<Archive>"))]
    pub archive: Option<Archive>,
}

/// The official file that the cases of a suite were taken from.
///
/// It stays in the repository of the suite and need not be in its package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Archive {
    /// The path of the file.
    pub path: SuitePath,
    /// The checksum of the file.
    pub sha256: Sha256Digest,
}
