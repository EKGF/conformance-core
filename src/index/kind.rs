//! Kinds of checks.

use {
    serde::{Deserialize, Serialize},
    std::fmt,
};

/// The kind of a check. The kind holds the right answer.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum CheckKind {
    /// The premise is consistent.
    Consistent,
    /// The premise is inconsistent.
    Inconsistent,
    /// The goal follows.
    Entails,
    /// The goal does not follow.
    NotEntails,
    /// The goal is the exact set of facts.
    Closure,
    /// The document can be read.
    Read,
    /// The document must be refused.
    Refuse,
    /// Two documents have the same content.
    Same,
    /// The document can be written in another syntax.
    Write,
    /// The documents are in a profile.
    Member,
    /// The documents are not in a profile.
    NotMember,
    /// The data has no violation of the shapes.
    Conforms,
    /// The data violates the shapes.
    Violates,
    /// The shapes can't be used, so there is no report.
    ValidateFails,
    /// The rules give exactly these new facts.
    Derive,
    /// The rules can't be used.
    DeriveFails,
    /// The expression gives exactly these nodes.
    Evaluate,
    /// The expression can't be evaluated.
    EvaluateFails,
    /// The query gives exactly this result.
    Query,
    /// The query must fail.
    QueryFails,
    /// The update gives exactly this dataset.
    Update,
    /// The update must fail.
    UpdateFails,
    /// The result of the query can be written in a format.
    WriteResult,
}

impl CheckKind {
    /// All kinds, in the order of summaries.
    pub const ALL: [Self; 23] = [
        Self::Consistent,
        Self::Inconsistent,
        Self::Entails,
        Self::NotEntails,
        Self::Closure,
        Self::Read,
        Self::Refuse,
        Self::Same,
        Self::Write,
        Self::Member,
        Self::NotMember,
        Self::Conforms,
        Self::Violates,
        Self::ValidateFails,
        Self::Derive,
        Self::DeriveFails,
        Self::Evaluate,
        Self::EvaluateFails,
        Self::Query,
        Self::QueryFails,
        Self::Update,
        Self::UpdateFails,
        Self::WriteResult,
    ];

    /// The kind that asks the same with the other answer. Not every kind has
    /// one.
    #[must_use]
    pub const fn opposite(self) -> Option<Self> {
        match self {
            Self::Consistent => Some(Self::Inconsistent),
            Self::Inconsistent => Some(Self::Consistent),
            Self::Entails => Some(Self::NotEntails),
            Self::NotEntails => Some(Self::Entails),
            Self::Read => Some(Self::Refuse),
            Self::Refuse => Some(Self::Read),
            Self::Member => Some(Self::NotMember),
            Self::NotMember => Some(Self::Member),
            Self::Conforms => Some(Self::Violates),
            Self::Violates => Some(Self::Conforms),
            Self::Closure |
            Self::Same |
            Self::Write |
            Self::ValidateFails |
            Self::Derive |
            Self::DeriveFails |
            Self::Evaluate |
            Self::EvaluateFails |
            Self::Query |
            Self::QueryFails |
            Self::Update |
            Self::UpdateFails |
            Self::WriteResult => None,
        }
    }

    /// The name of the kind in the index.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Consistent => "consistent",
            Self::Inconsistent => "inconsistent",
            Self::Entails => "entails",
            Self::NotEntails => "not-entails",
            Self::Closure => "closure",
            Self::Read => "read",
            Self::Refuse => "refuse",
            Self::Same => "same",
            Self::Write => "write",
            Self::Member => "member",
            Self::NotMember => "not-member",
            Self::Conforms => "conforms",
            Self::Violates => "violates",
            Self::ValidateFails => "validate-fails",
            Self::Derive => "derive",
            Self::DeriveFails => "derive-fails",
            Self::Evaluate => "evaluate",
            Self::EvaluateFails => "evaluate-fails",
            Self::Query => "query",
            Self::QueryFails => "query-fails",
            Self::Update => "update",
            Self::UpdateFails => "update-fails",
            Self::WriteResult => "write-result",
        }
    }
}

impl fmt::Display for CheckKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.as_str())
    }
}
