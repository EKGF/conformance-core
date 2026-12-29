//! Checks: one question about a case.

use {
    super::{
        CheckId,
        CheckKind,
        DocumentName,
        DocumentPart,
        ErratumId,
        Evaluation,
        ExpectedAnswer,
        GraphDocument,
        IriText,
        MediaType,
        ResultForm,
        Statement,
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
    /// The data conforms to the shapes.
    Conforms {
        /// The data.
        data:                  DocumentName,
        /// The shapes. This can be the same document.
        shapes:                DocumentName,
        /// Results of these severities make the data not conform. None when
        /// the standard says which.
        disallowed_severities: Option<Vec<IriText>>,
        /// The expected report.
        report:                DocumentName,
    },
    /// The data doesn't conform to the shapes.
    Violates {
        /// The data.
        data:                  DocumentName,
        /// The shapes. This can be the same document.
        shapes:                DocumentName,
        /// Results of these severities make the data not conform. None when
        /// the standard says which.
        disallowed_severities: Option<Vec<IriText>>,
        /// The expected report.
        report:                DocumentName,
    },
    /// The shapes can't be used, and a product must say so.
    ValidateFails {
        /// The data.
        data:                  DocumentName,
        /// The shapes. This can be the same document.
        shapes:                DocumentName,
        /// Results of these severities make the data not conform. None when
        /// the standard says which.
        disallowed_severities: Option<Vec<IriText>>,
    },
    /// The rules give these facts.
    Derive {
        /// The data.
        data:  DocumentName,
        /// The rules. This can be the same document.
        rules: DocumentName,
        /// Exactly the facts that are new.
        facts: DocumentName,
    },
    /// The rules can't be used, and a product must say so.
    DeriveFails {
        /// The data.
        data:  DocumentName,
        /// The rules. This can be the same document.
        rules: DocumentName,
    },
    /// The expression gives these nodes.
    Evaluate {
        /// The expression, and what it is evaluated on.
        evaluation: Evaluation,
        /// Whether the order of the nodes counts.
        ordered:    bool,
        /// Why literals are compared by value and datatype, and not by their
        /// text. None when the text counts, as nearly always.
        by_value:   Option<String>,
        /// Exactly the nodes that the expression gives.
        nodes:      DocumentName,
    },
    /// The expression can't be evaluated, and a product must say so.
    EvaluateFails {
        /// The expression, and what it is evaluated on.
        evaluation: Evaluation,
    },
    /// The query gives this result.
    Query {
        /// The query and its data.
        statement: Statement,
        /// The right result.
        expected:  ExpectedAnswer,
    },
    /// The query must fail, and a product must say so.
    QueryFails {
        /// The query and its data.
        statement: Statement,
    },
    /// The update gives this dataset.
    Update {
        /// The update and the dataset before it.
        statement: Statement,
        /// The whole dataset after it.
        result:    Vec<GraphDocument>,
    },
    /// The update must fail, and a product must say so.
    UpdateFails {
        /// The update and the dataset before it.
        statement: Statement,
    },
    /// The result of the query, written in a format, is this one.
    WriteResult {
        /// The query and its data.
        statement: Statement,
        /// The right result.
        expected:  ExpectedAnswer,
        /// The format to write: JSON, XML, CSV or TSV.
        write_as:  MediaType,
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
            Self::Conforms { .. } => CheckKind::Conforms,
            Self::Violates { .. } => CheckKind::Violates,
            Self::ValidateFails { .. } => CheckKind::ValidateFails,
            Self::Derive { .. } => CheckKind::Derive,
            Self::DeriveFails { .. } => CheckKind::DeriveFails,
            Self::Evaluate { .. } => CheckKind::Evaluate,
            Self::EvaluateFails { .. } => CheckKind::EvaluateFails,
            Self::Query { .. } => CheckKind::Query,
            Self::QueryFails { .. } => CheckKind::QueryFails,
            Self::Update { .. } => CheckKind::Update,
            Self::UpdateFails { .. } => CheckKind::UpdateFails,
            Self::WriteResult { .. } => CheckKind::WriteResult,
        }
    }

    /// The query or the update, for the kinds that have one.
    #[must_use]
    pub const fn statement(&self) -> Option<&Statement> {
        match self {
            Self::Query { statement, .. } |
            Self::QueryFails { statement } |
            Self::Update { statement, .. } |
            Self::UpdateFails { statement } |
            Self::WriteResult { statement, .. } => Some(statement),
            _ => None,
        }
    }

    /// Every document that a product is asked about. The expected result is
    /// not one of them.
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
            Self::Conforms { data, shapes: other, .. } |
            Self::Violates { data, shapes: other, .. } |
            Self::ValidateFails { data, shapes: other, .. } |
            Self::Derive { data, rules: other, .. } |
            Self::DeriveFails { data, rules: other } => {
                if data == other {
                    vec![data]
                } else {
                    vec![data, other]
                }
            },
            Self::Evaluate { evaluation, .. } |
            Self::EvaluateFails { evaluation } => vec![&evaluation.data],
            _ => self.statement().map_or_else(Vec::new, Statement::documents),
        }
    }

    /// Whether this is the goal of a closure, in any syntax. A product never
    /// gets that.
    pub(crate) fn is_closure_of(&self, name: &DocumentName) -> bool {
        matches!(self, Self::Closure { goal, .. }
            if goal.names().any(|goal| goal == name))
    }

    /// The documents with the expected result, and what they hold. Only an
    /// update can have more than one. A product never gets them. The older
    /// kinds name what they expect in their kind, or as the goal.
    #[must_use]
    pub fn expected(&self) -> Vec<(&DocumentName, DocumentPart)> {
        match self {
            Self::Conforms { report, .. } | Self::Violates { report, .. } => {
                vec![(report, DocumentPart::ExpectedReport)]
            },
            Self::Derive { facts, .. } => {
                vec![(facts, DocumentPart::ExpectedFacts)]
            },
            Self::Evaluate { nodes, .. } => {
                vec![(nodes, DocumentPart::ExpectedNodes)]
            },
            Self::Query { expected, .. } |
            Self::WriteResult { expected, .. } => {
                let part = match expected.form {
                    ResultForm::Graph => DocumentPart::ExpectedFacts,
                    ResultForm::Solutions | ResultForm::Boolean => {
                        DocumentPart::ExpectedSolutions
                    },
                };
                vec![(&expected.result, part)]
            },
            Self::Update { result, .. } => {
                result
                    .iter()
                    .map(|graph| (&graph.document, DocumentPart::ExpectedFacts))
                    .collect()
            },
            _ => Vec::new(),
        }
    }
}
