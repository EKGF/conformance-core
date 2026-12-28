//! Checks: one question about a case.

use {
    super::{
        CheckId,
        CheckKind,
        DocumentName,
        ErratumId,
        IriText,
        MediaType,
        check_record::CheckRecord,
    },
    crate::profile::ProfileToken,
    serde::Deserialize,
};

/// One question about a case, with the right answer in its kind.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(from = "CheckRecord")]
pub struct Check {
    /// The id of the check: the id of the case, a `/` and a name.
    pub id:                   CheckId,
    /// The question, with the fields of its kind.
    pub question:             CheckQuestion,
    /// The profiles that this check belongs to.
    pub profiles:             Vec<ProfileToken>,
    /// The semantics that it holds for. Empty when meaning plays no part.
    pub semantics:            Vec<ProfileToken>,
    /// Exactly these datatypes are recognized, besides those that the
    /// semantics always requires, in the order of their bytes. None when the
    /// semantics has no such parameter or fixes the set itself.
    pub recognized_datatypes: Option<Vec<IriText>>,
    /// Known mistakes in this check.
    pub errata:               Vec<ErratumId>,
    /// For a check with errata: the kind that is right, or none when nobody
    /// can say.
    pub corrected:            Option<CheckKind>,
}

impl Check {
    /// The kind of the check.
    #[must_use]
    pub const fn kind(&self) -> CheckKind { self.question.kind() }
}

/// A document, and the same content in other syntaxes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentChoice {
    /// The document that counts.
    pub normative:    DocumentName,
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
        goal:    DocumentChoice,
    },
    /// The goal does not follow from the premise.
    NotEntails {
        /// The facts and axioms.
        premise: DocumentChoice,
        /// What does not follow.
        goal:    DocumentChoice,
    },
    /// The goal is exactly the set of facts that the product gives for the
    /// premise.
    Closure {
        /// The facts and axioms.
        premise: DocumentChoice,
        /// All facts, nothing more and nothing less.
        goal:    DocumentChoice,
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
        profile:   ProfileToken,
    },
    /// The documents are not in the profile.
    NotMember {
        /// All documents that the label covers.
        documents: Vec<DocumentName>,
        /// The profile.
        profile:   ProfileToken,
    },
}

impl CheckQuestion {
    /// The premise, for the kinds that have one.
    pub(crate) const fn premise(&self) -> Option<&DocumentChoice> {
        match self {
            Self::Consistent { premise } |
            Self::Inconsistent { premise } |
            Self::Entails { premise, .. } |
            Self::NotEntails { premise, .. } |
            Self::Closure { premise, .. } => Some(premise),
            _ => None,
        }
    }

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
            },
            Self::Entails { premise, goal } |
            Self::NotEntails { premise, goal } |
            Self::Closure { premise, goal } => {
                premise.names().chain(goal.names()).collect()
            },
            Self::Read { document } |
            Self::Refuse { document } |
            Self::Write { document, .. } => {
                vec![document]
            },
            Self::Same { documents } => documents.iter().collect(),
            Self::Member { documents, .. } |
            Self::NotMember { documents, .. } => documents.iter().collect(),
        }
    }
}
