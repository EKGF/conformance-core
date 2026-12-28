//! The messages of the protocol.

use {
    super::ProcessError,
    crate::{
        index::{Encoding, IriText, MediaType, Pointer, ScopeVariable},
        judge::{Answer, ProductErrorKind, Task},
        product::Reply,
        profile::ProfileToken,
    },
    serde::{Deserialize, Serialize},
    std::path::PathBuf,
};

/// The version of the protocol.
pub(super) const PROTOCOL: u32 = 1;
/// The most characters of a wrong line, and of a message of a product, that are
/// kept.
const SHOWN: usize = 500;

/// The first line of the process.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Hello {
    protocol:               u32,
    pub(super) product:     String,
    pub(super) version:     String,
    #[serde(default)]
    pub(super) iri:         Option<IriText>,
    pub(super) tasks:       Vec<Task>,
    pub(super) semantics:   Vec<ProfileToken>,
    pub(super) media_types: Vec<MediaType>,
}

/// Only the version, whatever else is in the line.
#[derive(Deserialize)]
struct ProtocolProbe {
    protocol: u32,
}

impl Hello {
    pub(super) fn parse(line: &[u8]) -> Result<Self, ProcessError> {
        match serde_json::from_slice::<ProtocolProbe>(line) {
            Ok(ProtocolProbe { protocol }) if protocol != PROTOCOL => {
                Err(ProcessError::OtherProtocol {
                    found:     protocol,
                    supported: PROTOCOL,
                })
            },
            _ => {
                serde_json::from_slice(line).map_err(|error| {
                    wrong(format!("the first line is wrong: {error}"), line)
                })
            },
        }
    }
}

/// A question. All fields are always there, except the last two groups: a
/// worker that knows only the older tasks never sees them.
#[derive(Debug, Serialize)]
pub(super) struct Request<'q> {
    pub(super) id:                   u64,
    pub(super) task:                 Task,
    pub(super) profile:              &'q ProfileToken,
    pub(super) semantics:            Option<&'q ProfileToken>,
    pub(super) recognized_datatypes: Option<&'q [IriText]>,
    pub(super) premise:              Option<FileMessage<'q>>,
    pub(super) goal:                 Option<FileMessage<'q>>,
    pub(super) documents:            Vec<FileMessage<'q>>,
    pub(super) write_as:             Option<&'q MediaType>,
    pub(super) member_of:            Option<&'q ProfileToken>,
    pub(super) imports:              Vec<ImportMessage<'q>>,
    /// Where the process writes facts or another result.
    pub(super) facts:                PathBuf,
    /// Only there when the suite misses an import.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub(super) missing_imports:      &'q [IriText],
    /// Only there for the tasks that have such fields.
    #[serde(flatten)]
    pub(super) own:                  Option<OwnFields<'q>>,
}

/// The fields of one task. They are always there for that task, and never for
/// another one.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub(super) enum OwnFields<'q> {
    Validation {
        data:                  FileMessage<'q>,
        shapes:                FileMessage<'q>,
        disallowed_severities: Option<&'q [IriText]>,
    },
    Derivation {
        data:  FileMessage<'q>,
        rules: FileMessage<'q>,
    },
    Evaluation {
        data:       FileMessage<'q>,
        expression: &'q Pointer,
        focus:      Option<&'q Pointer>,
        scope:      &'q [ScopeVariable],
    },
    /// For a query, also when its result is written in a format.
    Query {
        query: FileMessage<'q>,
        #[serde(flatten)]
        about: AboutStatement<'q>,
    },
    Update {
        update: FileMessage<'q>,
        #[serde(flatten)]
        about:  AboutStatement<'q>,
    },
}

/// What a query or an update works on.
#[derive(Debug, Serialize)]
pub(super) struct AboutStatement<'q> {
    pub(super) dataset:  Vec<GraphMessage<'q>>,
    pub(super) services: Vec<ServiceMessage<'q>>,
    pub(super) requires: &'q [IriText],
}

/// A graph of a dataset.
#[derive(Debug, Serialize)]
pub(super) struct GraphMessage<'q> {
    pub(super) graph:    Option<&'q IriText>,
    pub(super) document: FileMessage<'q>,
}

/// An endpoint with its data.
#[derive(Debug, Serialize)]
pub(super) struct ServiceMessage<'q> {
    pub(super) endpoint: &'q IriText,
    pub(super) dataset:  Vec<GraphMessage<'q>>,
}

/// A document of a question.
#[derive(Debug, Serialize)]
pub(super) struct FileMessage<'q> {
    pub(super) path:              PathBuf,
    pub(super) media_type:        &'q MediaType,
    pub(super) base:              Option<&'q IriText>,
    pub(super) declared_encoding: Option<&'q Encoding>,
}

/// An imported document of a question.
#[derive(Debug, Serialize)]
pub(super) struct ImportMessage<'q> {
    pub(super) iri:      &'q IriText,
    pub(super) document: FileMessage<'q>,
}

/// The answer to a question.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AnswerMessage {
    id:            u64,
    answer:        AnswerName,
    #[serde(default)]
    contradiction: Option<bool>,
    #[serde(default)]
    reason:        Option<String>,
    #[serde(default)]
    error:         Option<ErrorName>,
    /// Yes or no, for `boolean`.
    #[serde(default)]
    value:         Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum AnswerName {
    Proved,
    Refuted,
    NotDerived,
    Consistent,
    Inconsistent,
    NoneFound,
    Accepted,
    Refused,
    Same,
    Different,
    Member,
    NotMember,
    Facts,
    Report,
    Nodes,
    Solutions,
    Boolean,
    Result,
    Conforms,
    DoesNotConform,
    Failure,
    Unsupported,
    Error,
}

/// The errors that a process can report. The others are for the runner to find.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum ErrorName {
    Syntax,
    Limit,
    Internal,
}

impl AnswerMessage {
    /// Reads the answer to the question with this id.
    pub(super) fn parse(line: &[u8], id: u64) -> Result<Reply, ProcessError> {
        let message: Self = serde_json::from_slice(line).map_err(|error| {
            wrong(format!("the answer is wrong: {error}"), line)
        })?;
        if message.id != id {
            return Err(wrong(
                format!("the answer to question {id} has another id"),
                line,
            ));
        }
        let name = message.answer;
        message.into_reply().ok_or_else(|| {
            wrong(
                format!("the answer {name:?} needs other fields, or fewer"),
                line,
            )
        })
    }

    fn into_reply(self) -> Option<Reply> {
        use AnswerName as N;
        if self.value.is_some() != (self.answer == N::Boolean) {
            return None;
        }
        let reason = self.reason.map(|reason| shorten(&reason));
        // Each answer has exactly the fields that belong to it.
        Some(Reply::Answer(
            match (
                self.answer,
                self.contradiction,
                reason,
                self.error,
            ) {
                (N::Facts, Some(contradiction), None, None) => {
                    return Some(Reply::Facts { contradiction });
                },
                (N::Report, None, None, None) => return Some(Reply::Report),
                (N::Nodes, None, None, None) => return Some(Reply::Nodes),
                (N::Solutions, None, None, None) => {
                    return Some(Reply::Solutions);
                },
                (N::Boolean, None, None, None) => {
                    return self.value.map(Reply::Boolean);
                },
                (N::Result, None, None, None) => return Some(Reply::Written),
                (N::Conforms, None, None, None) => Answer::Conforms,
                (N::DoesNotConform, None, None, None) => Answer::DoesNotConform,
                (N::Failure, None, Some(reason), None) => {
                    Answer::Failure(reason)
                },
                (N::Different, None, Some(reason), None) => {
                    Answer::Different(reason)
                },
                (N::Unsupported, None, Some(reason), None) => {
                    Answer::Unsupported(reason)
                },
                (N::Error, None, Some(reason), Some(error)) => {
                    Answer::error(
                        match error {
                            ErrorName::Syntax => ProductErrorKind::Syntax,
                            ErrorName::Limit => ProductErrorKind::Limit,
                            ErrorName::Internal => ProductErrorKind::Internal,
                        },
                        reason,
                    )
                },
                (N::Proved, None, None, None) => Answer::Proved,
                (N::Refuted, None, None, None) => Answer::Refuted,
                (N::NotDerived, None, None, None) => Answer::NotDerived,
                (N::Consistent, None, None, None) => Answer::Consistent,
                (N::Inconsistent, None, None, None) => Answer::Inconsistent,
                (N::NoneFound, None, None, None) => Answer::NoneFound,
                (N::Accepted, None, None, None) => Answer::Accepted,
                (N::Refused, None, None, None) => Answer::Refused,
                (N::Same, None, None, None) => Answer::Same,
                (N::Member, None, None, None) => Answer::Member,
                (N::NotMember, None, None, None) => Answer::NotMember,
                _ => return None,
            },
        ))
    }
}

pub(super) fn wrong(what: String, line: &[u8]) -> ProcessError {
    // No more than what is shown is looked at.
    let start = &line[..line.len().min(SHOWN * 4)];
    ProcessError::Line {
        what,
        line: shorten(&String::from_utf8_lossy(start)),
    }
}

fn shorten(text: &str) -> String {
    match text.char_indices().nth(SHOWN) {
        None => text.to_owned(),
        Some((end, _)) => format!("{}...", &text[..end]),
    }
}
