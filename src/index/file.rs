//! The whole index file.

use {
    super::{
        Case,
        CaseId,
        CheckQuestion,
        Erratum,
        ErratumId,
        FormatVersion,
        IndexError,
        Mistake,
        SuiteInfo,
        format::FormatProbe,
        validate::Validator,
    },
    crate::profile::UnlistedProfile,
    serde::{Deserialize, Serialize},
    std::collections::BTreeSet,
};

/// The content of `index.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Index {
    /// The version of the format.
    pub format: FormatVersion,
    /// Where the suite comes from.
    pub suite:  SuiteInfo,
    /// The cases, sorted by id.
    pub cases:  Vec<Case>,
    /// The mistakes that checks refer to.
    pub errata: Vec<Erratum>,
}

impl Index {
    /// The name of the file in the folder of a suite.
    pub const FILE_NAME: &'static str = "index.json";

    /// Reads an index and checks that its parts fit together.
    ///
    /// # Errors
    /// When the file is not valid, has another format, or contradicts itself.
    pub fn from_json(json: &[u8]) -> Result<Self, IndexError> {
        let index: Self = serde_json::from_slice(json)
            .map_err(|error| Self::explain(json, error))?;
        index.validate()?;
        Ok(index)
    }

    /// A file of a newer format fails in many ways. The format is the one to
    /// tell.
    fn explain(json: &[u8], error: serde_json::Error) -> IndexError {
        match serde_json::from_slice::<FormatProbe>(json) {
            Ok(probe) if probe.format != FormatVersion::SUPPORTED => {
                IndexError::UnsupportedFormat { found: probe.format }
            },
            _ => IndexError::Invalid(error),
        }
    }

    /// Checks that the parts of the index fit together.
    ///
    /// # Errors
    /// The first mistake.
    pub fn validate(&self) -> Result<(), Mistake> { Validator::new(self).run() }

    /// Writes the index the one way it must be written: the keys in order,
    /// two spaces of indentation, and a line end after the last line.
    ///
    /// # Errors
    /// When a value can't be written as JSON.
    pub fn to_json(&self) -> Result<String, IndexError> {
        let mut json = serde_json::to_string_pretty(self)?;
        json.push('\n');
        Ok(json)
    }

    /// The profiles and semantics in this index that the list of profiles does
    /// not have.
    ///
    /// Their checks still run and count. But each of them can be a spelling
    /// mistake, so a suite should look at this list.
    #[must_use]
    pub fn unlisted_profiles(&self) -> BTreeSet<UnlistedProfile> {
        let mut unlisted = BTreeSet::new();
        for check in self.cases.iter().flat_map(|case| &case.checks) {
            let member_of = match &check.question {
                CheckQuestion::Member { profile, .. } |
                CheckQuestion::NotMember { profile, .. } => Some(profile),
                _ => None,
            };
            let names = check
                .profiles
                .iter()
                .chain(&check.semantics)
                .chain(member_of);
            unlisted.extend(names.filter_map(|name| name.resolve().err()));
        }
        unlisted
    }

    /// The case with this id.
    #[must_use]
    pub fn case(&self, id: &CaseId) -> Option<&Case> {
        let at = self.cases.binary_search_by(|case| case.id.cmp(id)).ok()?;
        self.cases.get(at)
    }

    /// The erratum with this id.
    #[must_use]
    pub fn erratum(&self, id: &ErratumId) -> Option<&Erratum> {
        self.errata.iter().find(|erratum| erratum.id == *id)
    }
}
