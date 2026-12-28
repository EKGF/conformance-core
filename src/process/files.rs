//! Documents as files for the process.

use {
    super::{
        ProcessError,
        message::{
            AboutStatement,
            FileMessage,
            GraphMessage,
            ImportMessage,
            OwnFields,
            Request,
            ServiceMessage,
        },
    },
    crate::product::{Asked, GraphInput, Input, Question, StatementInput},
    std::{
        collections::HashMap,
        path::{Path, PathBuf},
    },
    tempfile::TempDir,
};

/// A temporary folder with the documents of a run.
///
/// Each document is written once. The names of the files don't tell the case
/// or the role of the document, because a product may not know them.
#[derive(Debug)]
pub(super) struct Files {
    folder:  TempDir,
    /// The files by checksum and ending.
    written: HashMap<(String, String), PathBuf>,
    count:   usize,
}

impl Files {
    pub(super) fn new() -> Result<Self, ProcessError> {
        let folder =
            tempfile::Builder::new().prefix("conformance-").tempdir()?;
        Ok(Self { folder, written: HashMap::new(), count: 0 })
    }

    /// The question as a message. Writes the documents that are new.
    pub(super) async fn request<'q>(
        &mut self,
        id: u64,
        question: &'q Question,
    ) -> Result<Request<'q>, ProcessError> {
        let (mut premise, mut goal, mut documents) = (None, None, Vec::new());
        let (mut write_as, mut member_of, mut own) = (None, None, None);
        match &question.asked {
            Asked::Consistency { premise: input } |
            Asked::Closure { premise: input } => {
                premise = Some(self.file(input).await?);
            },
            Asked::Entailment { premise: input, goal: asked } => {
                premise = Some(self.file(input).await?);
                if let Some(asked) = asked {
                    goal = Some(self.file(asked).await?);
                }
            },
            Asked::Reading { document } => {
                documents.push(self.file(document).await?);
            },
            Asked::Writing { document, write_as: syntax } => {
                documents.push(self.file(document).await?);
                write_as = Some(syntax);
            },
            Asked::Sameness { documents: both } => {
                for input in both {
                    documents.push(self.file(input).await?);
                }
            },
            Asked::Membership { documents: all, profile } => {
                for input in all {
                    documents.push(self.file(input).await?);
                }
                member_of = Some(profile);
            },
            Asked::Validation { data, shapes, disallowed_severities } => {
                own = Some(OwnFields::Validation {
                    data:                  self.file(data).await?,
                    shapes:                self.file(shapes).await?,
                    disallowed_severities: disallowed_severities.as_deref(),
                });
            },
            Asked::Derivation { data, rules } => {
                own = Some(OwnFields::Derivation {
                    data:  self.file(data).await?,
                    rules: self.file(rules).await?,
                });
            },
            Asked::Evaluation { data, expression, focus, scope } => {
                own = Some(OwnFields::Evaluation {
                    data: self.file(data).await?,
                    expression,
                    focus: focus.as_ref(),
                    scope,
                });
            },
            Asked::Querying(query) => {
                own = Some(self.query(query).await?);
            },
            Asked::ResultWriting { query, write_as: format } => {
                own = Some(self.query(query).await?);
                write_as = Some(format);
            },
            Asked::Updating(update) => {
                own = Some(OwnFields::Update {
                    update: self.file(&update.text).await?,
                    about:  self.about(update).await?,
                });
            },
        }
        let mut imports = Vec::new();
        for import in &question.imports {
            let document = self.file(&import.input).await?;
            imports.push(ImportMessage { iri: &import.iri, document });
        }
        Ok(Request {
            id,
            task: question.task(),
            profile: &question.profile,
            semantics: question.semantics.as_ref(),
            recognized_datatypes: question.recognized_datatypes.as_deref(),
            premise,
            goal,
            documents,
            write_as,
            member_of,
            imports,
            facts: self.folder.path().join(format!("facts-{id}.nq")),
            missing_imports: &question.missing_imports,
            own,
        })
    }

    async fn query<'q>(
        &mut self,
        query: &'q StatementInput,
    ) -> Result<OwnFields<'q>, ProcessError> {
        Ok(OwnFields::Query {
            query: self.file(&query.text).await?,
            about: self.about(query).await?,
        })
    }

    async fn about<'q>(
        &mut self,
        statement: &'q StatementInput,
    ) -> Result<AboutStatement<'q>, ProcessError> {
        let mut services = Vec::new();
        for service in &statement.services {
            services.push(ServiceMessage {
                endpoint: &service.endpoint,
                dataset:  self.dataset(&service.dataset).await?,
            });
        }
        Ok(AboutStatement {
            dataset: self.dataset(&statement.dataset).await?,
            services,
            requires: &statement.requires,
        })
    }

    async fn dataset<'q>(
        &mut self,
        dataset: &'q [GraphInput],
    ) -> Result<Vec<GraphMessage<'q>>, ProcessError> {
        let mut graphs = Vec::new();
        for graph in dataset {
            graphs.push(GraphMessage {
                graph:    graph.graph.as_ref(),
                document: self.file(&graph.document).await?,
            });
        }
        Ok(graphs)
    }

    async fn file<'q>(
        &mut self,
        input: &'q Input,
    ) -> Result<FileMessage<'q>, ProcessError> {
        Ok(FileMessage {
            path:              self.path(input).await?,
            media_type:        input.media_type(),
            base:              input.base(),
            declared_encoding: input.declared_encoding(),
        })
    }

    async fn path(&mut self, input: &Input) -> Result<PathBuf, ProcessError> {
        let document = input.document();
        let ending = document.path.extension().unwrap_or("txt");
        let key = (document.sha256.to_string(), ending.to_owned());
        if let Some(path) = self.written.get(&key) {
            return Ok(path.clone());
        }
        self.count += 1;
        let path = self
            .folder
            .path()
            .join(format!("document-{}.{ending}", self.count));
        let mut content = input.open().await.map_err(std::io::Error::other)?;
        let mut file = tokio::fs::File::create(&path).await?;
        tokio::io::copy(&mut content, &mut file).await?;
        tokio::io::AsyncWriteExt::flush(&mut file).await?;
        self.written.insert(key, path.clone());
        Ok(path)
    }

    /// Removes a file with facts, if the process wrote one.
    pub(super) async fn remove(path: &Path) -> Result<(), ProcessError> {
        match tokio::fs::remove_file(path).await {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                Err(error.into())
            },
            _ => Ok(()),
        }
    }
}
