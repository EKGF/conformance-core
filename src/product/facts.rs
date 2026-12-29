//! Takes the facts of a product and makes an answer out of them.

use {
    super::{prepare::goal_facts, statement_look::StatementLook},
    crate::{
        comparison::{ResultComparison, ResultKind, node_fact},
        index::{Case, Check, CheckKind, CheckQuestion, Document},
        judge::Task,
        rdf::{
            ComparisonError,
            ComparisonLimit,
            Fact,
            FactReader,
            FactSet,
            FactSyntax,
            GoalSearch,
            ReadError,
            Term,
            TermPlaces,
        },
        results::{StatementAnswer, head_facts, row_facts},
        suite::{Suite, SuiteError},
    },
    std::collections::HashSet,
    tokio::io::AsyncRead,
};

/// Takes the facts of a product, one at a time.
///
/// Each call returns after the fact has been looked at, so a product can't
/// send faster than the facts are judged.
#[derive(Debug)]
pub struct FactSink {
    pub(super) task:  Task,
    pub(super) look:  Look,
    pub(super) fault: Option<Fault>,
    /// The nodes that came through [`FactSink::send_node`], or the rows that
    /// came through [`FactSink::send_row`].
    nodes:            usize,
    /// The columns of a result are known.
    has_columns:      bool,
}

#[derive(Debug)]
pub(super) enum Look {
    /// Looks for a goal.
    Goal(Box<GoalSearch>),
    /// Keeps the facts for a comparison with the expected ones.
    Compare { expected: FactSet, given: FactSet },
    /// Keeps a result that can belong to its input.
    Result(Box<ResultComparison>),
    /// Keeps the result of a query or an update.
    Statement(Box<StatementLook>),
    /// The suite has nothing to compare the facts with.
    Nothing,
}

/// Why the sink takes no more facts. It is kept, because a product can forget
/// to look at the error, and then what came before it is not the whole answer.
#[derive(Debug, Clone)]
pub(super) enum Fault {
    Limit(ComparisonError),
    Other(String),
}

impl From<&SinkError> for Fault {
    fn from(error: &SinkError) -> Self {
        match error {
            SinkError::Limit(limit) => Self::Limit(*limit),
            other => Self::Other(other.to_string()),
        }
    }
}

impl From<Fault> for SinkError {
    fn from(fault: Fault) -> Self {
        match fault {
            Fault::Limit(limit) => Self::Limit(limit),
            Fault::Other(why) => Self::Before(why),
        }
    }
}

/// The sink takes no more facts.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SinkError {
    /// There are too many facts.
    #[error(transparent)]
    Limit(#[from] ComparisonError),
    /// The facts are not N-Triples or N-Quads.
    #[error("the facts can't be read: {0}")]
    Read(#[from] ReadError),
    /// The source of a file with a result gives an error.
    #[error("the result can't be read: {0}")]
    Source(#[from] std::io::Error),
    /// The columns of a result are wrong.
    #[error("the columns are wrong: {0}")]
    Columns(String),
    /// There was an error before this one, so the answer is lost.
    #[error("{0}")]
    Before(String),
}

impl FactSink {
    const fn new(task: Task, look: Look) -> Self {
        Self {
            task,
            look,
            fault: None,
            nodes: 0,
            has_columns: false,
        }
    }

    /// The sink for a check. It reads the expected facts, if the suite has
    /// them.
    pub(super) async fn for_check(
        suite: &Suite,
        case: &Case,
        check: &Check,
        limit: ComparisonLimit,
    ) -> Result<Self, SuiteError> {
        let task = check.kind().task();
        if let Some(look) =
            StatementLook::new(suite, case, &check.question, limit).await?
        {
            let look = Look::Statement(Box::new(look));
            return Ok(Self::new(task, look));
        }
        if let Some(kind) = Self::result_kind(&check.question) {
            let look = Look::Result(Box::new(
                Self::result(suite, case, check, kind, limit).await?,
            ));
            return Ok(Self::new(task, look));
        }
        let expected = match &check.question {
            CheckQuestion::Entails { goal, .. } |
            CheckQuestion::NotEntails { goal, .. } |
            CheckQuestion::Closure { goal, .. } => goal_facts(case, goal),
            CheckQuestion::Read { document } |
            CheckQuestion::Write { document, .. } => case.as_facts(document),
            _ => None,
        };
        let look = match expected {
            None => Look::Nothing,
            Some(document) => {
                let expected = Self::read(suite, document, limit).await?;
                if task == Task::Entailment {
                    Look::Goal(Box::new(GoalSearch::new(expected, limit)))
                } else {
                    Look::Compare { expected, given: FactSet::new(limit) }
                }
            },
        };
        Ok(Self::new(task, look))
    }

    /// What a product sends for the kinds whose result belongs to its input.
    const fn result_kind(question: &CheckQuestion) -> Option<ResultKind> {
        use CheckQuestion as Q;
        match question {
            Q::Conforms { .. } |
            Q::Violates { .. } |
            Q::ValidateFails { .. } => Some(ResultKind::Report),
            Q::Derive { .. } | Q::DeriveFails { .. } => Some(ResultKind::Facts),
            Q::Evaluate { ordered, by_value, .. } => {
                Some(ResultKind::Nodes {
                    ordered:  *ordered,
                    by_value: by_value.is_some(),
                })
            },
            Q::EvaluateFails { .. } => {
                Some(ResultKind::Nodes { ordered: true, by_value: false })
            },
            _ => None,
        }
    }

    /// The comparison with the expected result, which is looked at first.
    async fn result(
        suite: &Suite,
        case: &Case,
        check: &Check,
        kind: ResultKind,
        limit: ComparisonLimit,
    ) -> Result<ResultComparison, SuiteError> {
        let mut comparison = ResultComparison::new(kind, limit);
        let expected = check.question.expected();
        let Some(document) =
            expected.first().and_then(|(name, _)| case.document(name))
        else {
            return Ok(comparison);
        };
        let expected = Self::read(suite, document, limit).await?;
        let right = match check.kind() {
            CheckKind::Conforms => Some(true),
            CheckKind::Violates => Some(false),
            _ => None,
        };
        match comparison.expect(expected) {
            Ok(conforms) if conforms == right => Ok(comparison),
            Ok(_) => {
                Err(Self::wrong(
                    document,
                    format!(
                        "sh:conforms doesn't fit the kind {}",
                        check.kind()
                    ),
                ))
            },
            Err(error) => Err(Self::wrong(document, error.to_string())),
        }
    }

    fn wrong(document: &Document, why: String) -> SuiteError {
        SuiteError::Facts { path: document.path.clone(), why }
    }

    pub(super) async fn read(
        suite: &Suite,
        document: &Document,
        limit: ComparisonLimit,
    ) -> Result<FactSet, SuiteError> {
        let wrong = |why| Self::wrong(document, why);
        let syntax = if document.media_type.as_str() == "application/n-triples"
        {
            FactSyntax::NTriples
        } else {
            FactSyntax::NQuads
        };
        // A recorded closure may have a literal as a subject.
        let mut reader = FactReader::new(suite.open(document).await?, syntax)
            .places(TermPlaces::Generalized);
        let mut facts = FactSet::new(limit);
        while let Some(fact) = reader
            .next()
            .await
            .map_err(|error| wrong(error.to_string()))?
        {
            facts
                .insert(fact)
                .map_err(|error| wrong(error.to_string()))?;
        }
        Ok(facts)
    }

    /// Takes one fact.
    ///
    /// # Errors
    /// When there are too many facts. The product should stop then.
    #[allow(
        clippy::unused_async,
        clippy::unused_async_trait_impl,
        reason = "a sink that has to wait must fit in here later"
    )]
    pub async fn send(&mut self, fact: Fact) -> Result<(), SinkError> {
        self.is_open()?;
        let result = match &mut self.look {
            Look::Goal(search) => search.see(&fact),
            Look::Compare { given, .. } => given.insert(fact),
            Look::Result(comparison) => comparison.see(fact),
            Look::Statement(statement) => statement.see(fact),
            Look::Nothing => Ok(()),
        };
        result.map_err(|error| self.close(error))
    }

    fn is_open(&self) -> Result<(), SinkError> {
        self.fault.clone().map_or(Ok(()), |fault| Err(fault.into()))
    }

    /// Remembers an error.
    fn close(&mut self, error: impl Into<SinkError>) -> SinkError {
        let error = error.into();
        self.fault = Some((&error).into());
        error
    }

    /// Takes the next node of an evaluation.
    ///
    /// # Errors
    /// When there are too many nodes.
    pub async fn send_node(
        &mut self,
        node: impl Into<Term>,
    ) -> Result<(), SinkError> {
        self.nodes += 1;
        self.send(node_fact(self.nodes, node.into())).await
    }

    /// Takes the names of the columns of a result, without `?`. Call it once,
    /// also for columns that never have a value.
    ///
    /// # Errors
    /// When there are too many, when a name is there twice, or when it was
    /// called before.
    pub async fn send_columns(
        &mut self,
        columns: impl IntoIterator<Item = impl Into<String>>,
    ) -> Result<(), SinkError> {
        self.is_open()?;
        let columns: Vec<String> =
            columns.into_iter().map(Into::into).collect();
        // Equal facts are one fact, so nobody could see this later.
        let mut names = HashSet::new();
        let twice = columns.iter().find(|name| !names.insert(name.as_str()));
        let wrong = if std::mem::replace(&mut self.has_columns, true) {
            Some("they were sent before".to_owned())
        } else {
            twice.map(|name| format!("{name:?} is there twice"))
        };
        if let Some(why) = wrong {
            return Err(self.close(SinkError::Columns(why)));
        }
        for fact in head_facts(columns) {
            self.send(fact).await?;
        }
        Ok(())
    }

    /// Takes the next row of a result: the names of the columns that have a
    /// value, each with its value.
    ///
    /// # Errors
    /// When there are too many.
    pub async fn send_row(
        &mut self,
        cells: impl IntoIterator<Item = (impl Into<String>, Term)>,
    ) -> Result<(), SinkError> {
        self.nodes += 1;
        for fact in row_facts(self.nodes, cells) {
            self.send(fact).await?;
        }
        Ok(())
    }

    /// Takes a file with a result, in the format that was asked for.
    ///
    /// # Errors
    /// When the file is too long or can't be read.
    pub async fn send_written(
        &mut self,
        source: impl AsyncRead + Unpin,
    ) -> Result<(), SinkError> {
        self.is_open()?;
        let text = match StatementAnswer::text(source).await {
            Ok(text) => text.map_err(SinkError::from),
            Err(error) => Err(error.into()),
        };
        let text = text.map_err(|error| self.close(error))?;
        if let Look::Statement(statement) = &mut self.look {
            statement.write(text);
        }
        Ok(())
    }

    /// Takes all facts of a stream of N-Quads. N-Triples is a part of N-Quads.
    /// Any term may stand in any place, because rules can give such facts.
    ///
    /// # Errors
    /// When a line is wrong or there are too many facts.
    pub async fn send_all(
        &mut self,
        source: impl AsyncRead + Unpin,
    ) -> Result<(), SinkError> {
        self.is_open()?;
        let mut reader = FactReader::new(source, FactSyntax::NQuads)
            .places(TermPlaces::Generalized);
        while let Some(fact) =
            reader.next().await.map_err(|error| self.close(error))?
        {
            self.send(fact).await?;
        }
        Ok(())
    }
}
