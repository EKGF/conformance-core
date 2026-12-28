//! The question that a product gets.

use {
    super::{FactSink, ImportedInput, Input},
    crate::{
        index::{
            Case,
            Check,
            CheckQuestion,
            Document,
            DocumentChoice,
            DocumentName,
            IriText,
            MediaType,
        },
        judge::Task,
        profile::ProfileToken,
        rdf::ComparisonLimit,
        suite::{Suite, SuiteError},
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
        }
    }

    /// The documents that the premise is made of: the premise itself and
    /// everything that it imports, directly or not, each once. Empty when the
    /// question has no premise.
    ///
    /// So a product need not follow `owl:imports` itself. Blank nodes of two
    /// documents are never the same, whatever their labels.
    #[must_use]
    pub fn sources(&self) -> Vec<&Input> {
        let (Asked::Consistency { premise } |
        Asked::Entailment { premise, .. } |
        Asked::Closure { premise }) = &self.asked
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
        }
    }
}

/// A question that is ready to be asked, or the reason why it can't be.
pub(crate) enum Prepared {
    Ask(Box<Question>, FactSink),
    /// The product can't read a document of the question.
    Unreadable(String),
}

/// Makes the question of a check for a product that reads what `reads` accepts.
pub(crate) async fn prepare(
    suite: &Suite,
    case: &Case,
    check: &Check,
    (profile, semantics): (&ProfileToken, Option<&ProfileToken>),
    reads: impl Fn(&MediaType) -> bool,
    limit: ComparisonLimit,
) -> Result<Prepared, SuiteError> {
    let chooser = Chooser { suite, case, reads };
    let asked = match chooser.ask(&check.question) {
        Ok(asked) => asked,
        Err(why) => return Ok(Prepared::Unreadable(why)),
    };
    let imports = match chooser.imports(&check.question, &asked) {
        Ok(imports) => imports,
        Err(why) => return Ok(Prepared::Unreadable(why)),
    };
    let missing = case.imports.iter().filter(|i| i.document.is_none());
    let missing_imports = missing.map(|i| i.iri.clone()).collect();
    let profile = profile.clone();
    let question = Question {
        profile,
        semantics: semantics.cloned(),
        recognized_datatypes: check.recognized_datatypes.clone(),
        asked,
        imports,
        missing_imports,
    };
    // Looked at before the product gets them, so that a damaged suite is not
    // its fault.
    for input in question
        .inputs()
        .into_iter()
        .chain(question.imports.iter().map(|i| &i.input))
    {
        input.open().await?;
    }
    let sink = FactSink::for_check(suite, case, check, limit).await?;
    Ok(Prepared::Ask(Box::new(question), sink))
}

/// Chooses the versions of documents that a product can read.
struct Chooser<'s, R> {
    suite: &'s Suite,
    case:  &'s Case,
    reads: R,
}

impl<R: Fn(&MediaType) -> bool> Chooser<'_, R> {
    fn ask(&self, question: &CheckQuestion) -> Result<Asked, String> {
        use CheckQuestion as Q;
        Ok(match question {
            Q::Consistent { premise } | Q::Inconsistent { premise } => {
                Asked::Consistency { premise: self.logic(premise.names())? }
            },
            Q::Entails { premise, goal } | Q::NotEntails { premise, goal } => {
                let premise = self.logic(premise.names())?;
                let goal = match self.logic(goal.names()) {
                    Ok(goal) => Some(goal),
                    Err(_) if goal_facts(self.case, goal).is_some() => None,
                    Err(why) => return Err(why),
                };
                Asked::Entailment { premise, goal }
            },
            Q::Closure { premise, .. } => {
                Asked::Closure { premise: self.logic(premise.names())? }
            },
            Q::Read { document } | Q::Refuse { document } => {
                Asked::Reading { document: self.exact(document)? }
            },
            Q::Same { documents: [first, second] } => {
                Asked::Sameness {
                    documents: Box::new([
                        self.exact(first)?,
                        self.exact(second)?,
                    ]),
                }
            },
            Q::Write { document, write_as } => {
                Asked::Writing {
                    document: self.exact(document)?,
                    write_as: write_as.clone(),
                }
            },
            Q::Member { documents, profile } |
            Q::NotMember { documents, profile } => {
                Asked::Membership {
                    documents: documents
                        .iter()
                        .map(|d| self.exact(d))
                        .collect::<Result<_, _>>()?,
                    profile:   profile.clone(),
                }
            },
        })
    }

    /// The imports of the case. When an import leads back to the premise, it is
    /// the same version of the premise that the product gets.
    fn imports(
        &self,
        question: &CheckQuestion,
        asked: &Asked,
    ) -> Result<Vec<ImportedInput>, String> {
        let premise = match (question.premise(), asked) {
            (
                Some(names),
                Asked::Consistency { premise } |
                Asked::Entailment { premise, .. } |
                Asked::Closure { premise },
            ) => Some((names, premise)),
            _ => None,
        };
        let input = |document: &DocumentName| {
            match premise {
                Some((names, input))
                    if names.names().any(|n| n == document) =>
                {
                    Ok(input.clone())
                },
                _ => self.logic(std::iter::once(document)),
            }
        };
        self.case
            .imports
            .iter()
            .filter_map(|import| Some((&import.iri, import.document.as_ref()?)))
            .map(|(iri, document)| {
                Ok(ImportedInput {
                    iri:   iri.clone(),
                    input: input(document)?,
                })
            })
            .collect()
    }

    /// The first document that the product reads: the one that counts, an
    /// alternative, or our conversion of one of them.
    fn logic<'n>(
        &self,
        names: impl Iterator<Item = &'n DocumentName>,
    ) -> Result<Input, String> {
        let names: Vec<_> = names.collect();
        let direct = names.iter().filter_map(|name| self.case.document(name));
        let converted = self.case.documents.iter().filter(|document| {
            names.iter().any(|name| document.is_version_of(name))
        });
        let versions: Vec<&Document> = direct.chain(converted).collect();
        self.first(&versions)
    }

    /// This document and no other version, because the question is about its
    /// syntax.
    fn exact(&self, name: &DocumentName) -> Result<Input, String> {
        self.first(&Vec::from_iter(self.case.document(name)))
    }

    fn first(&self, versions: &[&Document]) -> Result<Input, String> {
        let found = versions
            .iter()
            .find(|document| (self.reads)(&document.media_type));
        found
            .map(|document| Input::new(self.suite, document))
            .ok_or_else(|| {
                let types: Vec<_> =
                    versions.iter().map(|d| d.media_type.as_str()).collect();
                format!("the product reads none of: {}", types.join(", "))
            })
    }
}

/// A version of the goal that the runner can read itself.
pub(super) fn goal_facts<'c>(
    case: &'c Case,
    goal: &DocumentChoice,
) -> Option<&'c Document> {
    goal.names().find_map(|name| case.as_facts(name))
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
                _ => true,
            }
        };
        let names = self
            .inputs()
            .into_iter()
            .map(|input| &input.document().name);
        names.filter(|name| !counts(name)).cloned().collect()
    }
}
