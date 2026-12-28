//! Checks: one question about a case.

use super::check_record::CheckRecord;
use super::{CheckId, DocumentName, ErratumId, MediaType};
use crate::profile::ProfileToken;
use serde::Deserialize;
use std::fmt;

/// One question about a case, with the right answer in its kind.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(from = "CheckRecord")]
pub struct Check {
    /// The id of the check: the id of the case, a `/` and a name.
    pub id: CheckId,
    /// The question, with the fields of its kind.
    pub question: CheckQuestion,
    /// The profiles that this check belongs to.
    pub profiles: Vec<ProfileToken>,
    /// The semantics that it holds for. Empty when meaning plays no part.
    pub semantics: Vec<ProfileToken>,
    /// Known mistakes in this check.
    pub errata: Vec<ErratumId>,
}

impl Check {
    /// The kind of the check.
    #[must_use]
    pub const fn kind(&self) -> CheckKind {
        self.question.kind()
    }
}

/// A document, and the same content in other syntaxes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentChoice {
    /// The document that counts.
    pub normative: DocumentName,
    /// The same content in other syntaxes, as the source claims.
    pub alternatives: Vec<DocumentName>,
}

impl DocumentChoice {
    /// The normative document, then the alternatives.
    pub fn names(&self) -> impl Iterator<Item = &DocumentName> {
        std::iter::once(&self.normative).chain(&self.alternatives)
    }
}

/// The question of a check. Each kind has the fields that it needs.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CheckQuestion {
    /// The premise is consistent.
    Consistent {
        /// The facts and axioms.
        premise: DocumentChoice,
    },
    /// The premise is inconsistent.
    Inconsistent {
        /// The facts and axioms.
        premise: DocumentChoice,
    },
    /// The goal follows from the premise.
    Entails {
        /// The facts and axioms.
        premise: DocumentChoice,
        /// What follows.
        goal: DocumentChoice,
    },
    /// The goal does not follow from the premise.
    NotEntails {
        /// The facts and axioms.
        premise: DocumentChoice,
        /// What does not follow.
        goal: DocumentChoice,
    },
    /// The goal is exactly the set of facts that the product gives for the premise.
    Closure {
        /// The facts and axioms.
        premise: DocumentChoice,
        /// All facts, nothing more and nothing less.
        goal: DocumentChoice,
    },
    /// The document is right and can be read.
    Read {
        /// The document to read.
        document: DocumentName,
    },
    /// The document is wrong and must be refused.
    Refuse {
        /// The document to refuse.
        document: DocumentName,
    },
    /// Two documents have the same content.
    Same {
        /// The two documents.
        documents: [DocumentName; 2],
    },
    /// The document, written in a syntax and read again, has the same content.
    Write {
        /// The document to read first.
        document: DocumentName,
        /// The syntax to write.
        write_as: MediaType,
    },
    /// The documents are in the profile.
    Member {
        /// All documents that the label covers.
        documents: Vec<DocumentName>,
        /// The profile.
        profile: ProfileToken,
    },
    /// The documents are not in the profile.
    NotMember {
        /// All documents that the label covers.
        documents: Vec<DocumentName>,
        /// The profile.
        profile: ProfileToken,
    },
}

impl CheckQuestion {
    /// The kind of the question.
    #[must_use]
    pub const fn kind(&self) -> CheckKind {
        match self {
            Self::Consistent { .. } => CheckKind::Consistent,
            Self::Inconsistent { .. } => CheckKind::Inconsistent,
            Self::Entails { .. } => CheckKind::Entails,
            Self::NotEntails { .. } => CheckKind::NotEntails,
            Self::Closure { .. } => CheckKind::Closure,
            Self::Read { .. } => CheckKind::Read,
            Self::Refuse { .. } => CheckKind::Refuse,
            Self::Same { .. } => CheckKind::Same,
            Self::Write { .. } => CheckKind::Write,
            Self::Member { .. } => CheckKind::Member,
            Self::NotMember { .. } => CheckKind::NotMember,
        }
    }

    /// Every document that the question names.
    #[must_use]
    pub fn documents(&self) -> Vec<&DocumentName> {
        match self {
            Self::Consistent { premise } | Self::Inconsistent { premise } => {
                premise.names().collect()
            }
            Self::Entails { premise, goal }
            | Self::NotEntails { premise, goal }
            | Self::Closure { premise, goal } => premise.names().chain(goal.names()).collect(),
            Self::Read { document } | Self::Refuse { document } | Self::Write { document, .. } => {
                vec![document]
            }
            Self::Same { documents } => documents.iter().collect(),
            Self::Member { documents, .. } | Self::NotMember { documents, .. } => {
                documents.iter().collect()
            }
        }
    }
}

/// The kind of a check. The kind holds the right answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
}

impl CheckKind {
    /// All kinds, in the order of summaries.
    pub const ALL: [Self; 11] = [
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
    ];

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
        }
    }
}

impl fmt::Display for CheckKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.as_str())
    }
}
