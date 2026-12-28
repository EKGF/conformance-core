//! The version of the index format.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The version of the index format. This crate knows one version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FormatVersion {
    /// Format 1.
    V1,
}

impl FormatVersion {
    /// The highest version that this crate reads.
    pub const SUPPORTED: u32 = 1;

    /// The number in the file.
    #[must_use]
    pub const fn number(self) -> u32 {
        match self {
            Self::V1 => 1,
        }
    }
}

impl Serialize for FormatVersion {
    fn serialize<S: Serializer>(
        &self,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_u32(self.number())
    }
}

impl<'de> Deserialize<'de> for FormatVersion {
    fn deserialize<D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Self, D::Error> {
        match u32::deserialize(deserializer)? {
            1 => Ok(Self::V1),
            other => {
                Err(serde::de::Error::custom(format_args!(
                    "format {other} is not supported"
                )))
            },
        }
    }
}

/// Only the format number of a file, whatever else is in it.
#[derive(Deserialize)]
pub(super) struct FormatProbe {
    pub(super) format: u32,
}

#[cfg(test)]
impl schemars::JsonSchema for FormatVersion {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "FormatVersion".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({ "description": "The version of this format.", "const": 1 })
    }
}
