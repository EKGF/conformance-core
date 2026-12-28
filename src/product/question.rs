//! The question that a product gets.

use {
    super::{ImportedInput, Input, StatementInput},
    crate::{
        index::{
            Check,
            CheckQuestion,
            DocumentName,
            IriText,
            MediaType,
            Pointer,
            ScopeVariable,
        },
        judge::Task,
        profile::ProfileToken,
    },
};

/// A question to a product. It never names the case, and never points to the
/// expected result. In some suites a document that the product has to read
/// also holds that result. A product must not look for it.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Question {
    /// The profile of the run.
    pub profile:              ProfileToken,
    /// The semantics of the run, if the run is for one.
    pub semantics:            Option<ProfileToken>,
    /// The datatypes that count as recognized, besides those that the
    /// semantics always requires, sorted. None when the semantics has no such
    /// parameter or fixes the set itself.
    ///
    /// A product with a fixed set may still answer some of these questions:
    /// see "Recognized datatypes" in `docs/process-protocol.md`.
    pub recognized_datatypes: Option<Vec<IriText>>,
    /// What is asked.
    pub asked:                Asked,
    /// Every document that the others import, by its address. A product must
    /// not use the network. For the documents of a premise, use
    /// [`Question::sources`].
    pub imports:              Vec<ImportedInput>,
    /// Imports whose document exists, but is not in the suite. A product goes
    /// on without them.
    pub missing_imports:      Vec<IriText>,
}

/// What is asked, with the documents.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Asked {
    /// Is the premise consistent?
    Consistency {
        /// The facts and axioms.
        premise: Input,
    },
    /// Does the goal follow from the premise?
    Entailment {
        /// The facts and axioms.
        premise: Input,
        /// What may follow. None when the product can't read it: then only
        /// facts are an answer, and the runner looks for the goal.
        goal:    Option<Input>,
    },
    /// Send all facts that follow from the premise, with the premise.
    Closure {
        /// The facts and axioms.
        premise: Input,
    },
    /// Can the document be read?
    Reading {
        /// The document.
        document: Input,
    },
    /// Do both documents have the same content?
    Sameness {
        /// The two documents.
        documents: Box<[Input; 2]>,
    },
    /// Write the document in another syntax and read that again.
    Writing {
        /// The document.
        document: Input,
        /// The syntax to write.
        write_as: MediaType,
    },
    /// Is each document in the profile? Each is an ontology of its own.
    Membership {
        /// The documents.
        documents: Vec<Input>,
        /// The profile that the question is about.
        profile:   ProfileToken,
    },
    /// Does the data conform to the shapes? Send the report. When both are the
    /// [same document](Input::is_same), read it once, so that its blank nodes
    /// stay the same.
    Validation {
        /// The data. Its own import statements don't count.
        data:                  Input,
        /// The shapes. [`Question::imports`] belongs to them.
        shapes:                Input,
        /// Results of these severities make the data not conform. None when
        /// the standard says which.
        disallowed_severities: Option<Vec<IriText>>,
    },
    /// Which new facts do the rules give?
    Derivation {
        /// The data.
        data:  Input,
        /// The rules. [`Question::imports`] belongs to them.
        rules: Input,
    },
    /// Which nodes does the expression give? Send them in the order in which it
    /// gives them.
    Evaluation {
        /// The data. The nodes of the other fields are in this document.
        data:       Input,
        /// The expression.
        expression: Pointer,
        /// The focus node, if there is one.
        focus:      Option<Pointer>,
        /// The variables that have a value.
        scope:      Vec<ScopeVariable>,
    },
    /// What does the query give?
    Querying(StatementInput),
    /// What is in the dataset after the update? Send all its facts, also those
    /// that were there before.
    Updating(StatementInput),
    /// Ask the query and write its result in a format.
    ResultWriting {
        /// The query.
        query:    StatementInput,
        /// The format: JSON, XML, CSV or TSV.
        write_as: MediaType,
    },
}

impl Question {
    /// The task.
    #[must_use]
    pub const fn task(&self) -> Task {
        match self.asked {
            Asked::Consistency { .. } => Task::Consistency,
            Asked::Entailment { .. } => Task::Entailment,
            Asked::Closure { .. } => Task::Closure,
            Asked::Reading { .. } => Task::Reading,
            Asked::Sameness { .. } => Task::Sameness,
            Asked::Writing { .. } => Task::Writing,
            Asked::Membership { .. } => Task::Membership,
            Asked::Validation { .. } => Task::Validation,
            Asked::Derivation { .. } => Task::Derivation,
            Asked::Evaluation { .. } => Task::Evaluation,
            Asked::Querying(_) => Task::Querying,
            Asked::Updating(_) => Task::Updating,
            Asked::ResultWriting { .. } => Task::ResultWriting,
        }
    }

    /// The documents that the premise, the shapes or the rules are made of: the
    /// document itself and everything that it imports, directly or not, each
    /// once. For an evaluation, those of the data. Empty for the other
    /// questions.
    ///
    /// So a product need not follow `owl:imports` itself. Blank nodes of two
    /// documents are never the same, whatever their labels.
    #[must_use]
    pub fn sources(&self) -> Vec<&Input> {
        let (Asked::Consistency { premise } |
        Asked::Entailment { premise, .. } |
        Asked::Closure { premise } |
        Asked::Validation { shapes: premise, .. } |
        Asked::Derivation { rules: premise, .. } |
        Asked::Evaluation { data: premise, .. }) = &self.asked
        else {
            return Vec::new();
        };
        let mut sources = vec![premise];
        for import in &self.imports {
            if !sources.iter().any(|known| known.is_same(&import.input)) {
                sources.push(&import.input);
            }
        }
        sources
    }

    /// The documents of the question itself, without the imports.
    pub(crate) fn inputs(&self) -> Vec<&Input> {
        match &self.asked {
            Asked::Consistency { premise } | Asked::Closure { premise } => {
                vec![premise]
            },
            Asked::Entailment { premise, goal } => {
                std::iter::once(premise).chain(goal).collect()
            },
            Asked::Reading { document } | Asked::Writing { document, .. } => {
                vec![document]
            },
            Asked::Sameness { documents } => documents.iter().collect(),
            Asked::Membership { documents, .. } => documents.iter().collect(),
            Asked::Validation { data, shapes: other, .. } |
            Asked::Derivation { data, rules: other } => {
                if data.is_same(other) {
                    vec![data]
                } else {
                    vec![data, other]
                }
            },
            Asked::Evaluation { data, .. } => vec![data],
            Asked::Querying(statement) |
            Asked::Updating(statement) |
            Asked::ResultWriting { query: statement, .. } => statement.inputs(),
        }
    }
}

impl Question {
    /// The documents of the question that are not the ones that count.
    pub(crate) fn versions(&self, check: &Check) -> Vec<DocumentName> {
        let counts = |name: &DocumentName| {
            match &check.question {
                CheckQuestion::Consistent { premise } |
                CheckQuestion::Inconsistent { premise } => {
                    premise.normative == *name
                },
                CheckQuestion::Entails { premise, goal } |
                CheckQuestion::NotEntails { premise, goal } |
                CheckQuestion::Closure { premise, goal } => {
                    premise.normative == *name || goal.normative == *name
                },
                other => other.documents().contains(&name),
            }
        };
        let names = self
            .inputs()
            .into_iter()
            .map(|input| &input.document().name);
        names.filter(|name| !counts(name)).cloned().collect()
    }
}
