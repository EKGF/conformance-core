//! Makes the question of a check, with the versions of documents that a product
//! can read.

use {
    super::{
        Asked,
        FactSink,
        GraphInput,
        ImportedInput,
        Input,
        Question,
        ServiceInput,
        StatementInput,
    },
    crate::{
        index::{
            Case,
            Check,
            CheckQuestion,
            Document,
            DocumentChoice,
            DocumentName,
            GraphDocument,
            MediaType,
            Statement,
        },
        profile::ProfileToken,
        rdf::ComparisonLimit,
        suite::{Suite, SuiteError},
    },
};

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
            Q::Conforms { data, shapes, disallowed_severities, .. } |
            Q::Violates { data, shapes, disallowed_severities, .. } |
            Q::ValidateFails { data, shapes, disallowed_severities } => {
                Asked::Validation {
                    data:                  self.version(data)?,
                    shapes:                self.version(shapes)?,
                    disallowed_severities: disallowed_severities.clone(),
                }
            },
            Q::Derive { data, rules, .. } | Q::DeriveFails { data, rules } => {
                Asked::Derivation {
                    data:  self.version(data)?,
                    rules: self.version(rules)?,
                }
            },
            Q::Evaluate { evaluation, .. } |
            Q::EvaluateFails { evaluation } => {
                Asked::Evaluation {
                    data:       self.version(&evaluation.data)?,
                    expression: evaluation.expression.clone(),
                    focus:      evaluation.focus.clone(),
                    scope:      evaluation.scope.clone(),
                }
            },
            Q::Query { statement, .. } | Q::QueryFails { statement } => {
                Asked::Querying(self.statement(statement)?)
            },
            Q::Update { statement, .. } | Q::UpdateFails { statement } => {
                Asked::Updating(self.statement(statement)?)
            },
            Q::WriteResult { statement, write_as, .. } => {
                Asked::ResultWriting {
                    query:    self.statement(statement)?,
                    write_as: write_as.clone(),
                }
            },
        })
    }

    fn statement(
        &self,
        statement: &Statement,
    ) -> Result<StatementInput, String> {
        let services = statement.services.iter().map(|service| {
            Ok(ServiceInput {
                endpoint: service.endpoint.clone(),
                dataset:  self.dataset(&service.dataset)?,
            })
        });
        Ok(StatementInput {
            text:     self.exact(&statement.text)?,
            dataset:  self.dataset(&statement.dataset)?,
            services: services.collect::<Result<_, String>>()?,
            requires: statement.requires.clone(),
        })
    }

    fn dataset(
        &self,
        dataset: &[GraphDocument],
    ) -> Result<Vec<GraphInput>, String> {
        let graph = |graph: &GraphDocument| {
            Ok(GraphInput {
                graph:    graph.graph.clone(),
                document: self.version(&graph.document)?,
            })
        };
        dataset.iter().map(graph).collect()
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
                // Data and shapes are found in the same way, so an import that
                // leads back to them is the same version of them.
                _ => self.version(document),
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
        let converted = names.iter().flat_map(|name| self.case.versions(name));
        let versions: Vec<&Document> = direct.chain(converted).collect();
        self.first(&versions)
    }

    /// The document, or our conversion of it.
    fn version(&self, name: &DocumentName) -> Result<Input, String> {
        self.logic(std::iter::once(name))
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
