//! What a product implements.

use {
    super::{FactSink, Question},
    crate::{
        index::{IriText, MediaType},
        judge::Answer,
    },
    std::future::{Future, ready},
};

/// A product under test, or the adapter around it.
///
/// The crate of a standard has more specific traits, and adapts them to this
/// one. The runner calls each check on a thread of its own, so an adapter
/// needs no futures that can move between threads.
pub trait Product: Send + Sync + 'static {
    /// Name and version, for the report. A product that runs as a process
    /// knows them after its start; until then this is none.
    fn identity(&self) -> Option<ProductIdentity>;

    /// Whether the product reads this syntax. The runner uses it to choose
    /// between the versions of a document.
    fn reads(&self, media_type: &MediaType) -> bool;

    /// Answers one question.
    ///
    /// A rules engine sends all its facts to `facts` and returns
    /// [`Reply::Facts`]; the runner then looks for the goal itself.
    fn answer(
        &self,
        question: &Question,
        facts: &mut FactSink,
    ) -> impl Future<Output = Reply>;

    /// Gets ready for a question. The time for this does not count for the
    /// check.
    ///
    /// # Errors
    /// The answer to give when the product can't get ready.
    fn prepare(&self) -> impl Future<Output = Result<(), Answer>> {
        ready(Ok(()))
    }

    /// Whether the runner must ask one question at a time.
    fn one_at_a_time(&self) -> bool { false }

    /// Cleans up after the last question.
    fn finish(&self) -> impl Future<Output = ()> { ready(()) }
}

/// Name and version of a product.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductIdentity {
    /// The name.
    pub name:    String,
    /// The version.
    pub version: String,
    /// The address of the product, for reports.
    pub iri:     Option<IriText>,
}

/// What a product gives back.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reply {
    /// An answer.
    Answer(Answer),
    /// All facts were sent to the sink. The runner makes the answer out of
    /// them. For a query these are the facts of the new graph, and for an
    /// update all facts of the dataset after it. For a derivation, these are
    /// only the new facts, and the same holds about blank nodes as for a
    /// report.
    Facts {
        /// Whether the product found a contradiction.
        contradiction: bool,
    },
    /// The validation report was sent to the sink, in the default graph. The
    /// runner compares it with the expected one.
    ///
    /// A blank node of the report can be one of the data or the shapes. Then
    /// also send the data, in the graph `urn:conformance:data`, and the
    /// shapes, if they are another document, in the graph
    /// `urn:conformance:shapes`. Otherwise nobody can check that it is the
    /// right one, and the report of the run says so.
    Report,
    /// The rows of a query were sent to the sink, with
    /// [`FactSink::send_columns`] and [`FactSink::send_row`].
    Solutions,
    /// The query says yes or no.
    Boolean(bool),
    /// The result of the query was written in the format that was asked for,
    /// and sent with [`FactSink::send_written`].
    Written,
    /// The nodes were sent to the sink with [`FactSink::send_node`], in their
    /// order. About blank nodes the same holds as for a report.
    Nodes,
}

impl From<Answer> for Reply {
    fn from(answer: Answer) -> Self { Self::Answer(answer) }
}
