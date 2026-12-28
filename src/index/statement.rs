//! What a check on a query or an update asks.

use {
    super::{ColumnName, DocumentName, IriText},
    serde::{Deserialize, Serialize},
};

/// A document that is a graph of a dataset, or a whole dataset.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct GraphDocument {
    /// The name of the graph. Null for the default graph, and for a document
    /// with named graphs of its own.
    #[serde(deserialize_with = "super::nullable")]
    #[cfg_attr(test, schemars(with = "super::nullable::Nullable<IriText>"))]
    pub graph:    Option<IriText>,
    /// The document. More documents for one graph are merged, and their blank
    /// nodes stay apart.
    pub document: DocumentName,
}

/// The data that an endpoint of `SERVICE` has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ServiceData {
    /// The address in the query.
    pub endpoint: IriText,
    /// The dataset that the endpoint asks.
    pub dataset:  Vec<GraphDocument>,
}

/// A query or an update, and what it works on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    /// The document with the query or the update.
    pub text:     DocumentName,
    /// The dataset. `FROM <x>` in a query means the graph `x` of this dataset.
    pub dataset:  Vec<GraphDocument>,
    /// The endpoints that the query calls.
    pub services: Vec<ServiceData>,
    /// Features that a product may leave out, named by an address. A product
    /// without one of them may say that it doesn't support the check.
    pub requires: Vec<IriText>,
}

impl Statement {
    /// Every document of the question, each once.
    pub(super) fn documents(&self) -> Vec<&DocumentName> {
        let services = self.services.iter().flat_map(|s| &s.dataset);
        let mut names = vec![&self.text];
        for graph in self.dataset.iter().chain(services) {
            if !names.contains(&&graph.document) {
                names.push(&graph.document);
            }
        }
        names
    }
}

/// What kind of result a query gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ResultForm {
    /// Rows, from `SELECT`.
    Solutions,
    /// Yes or no, from `ASK`.
    Boolean,
    /// A graph, from `CONSTRUCT`.
    Graph,
}

/// The right result of a query, and what counts in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedAnswer {
    /// What kind of result it is.
    pub form:       ResultForm,
    /// Whether the order of the rows counts.
    pub ordered:    bool,
    /// Whether a row may be there less often than expected, but at least once.
    pub reduced:    bool,
    /// The columns whose values come from a calculation. There a number may
    /// have another spelling, such as `2.0` for `2.00`.
    pub calculated: Vec<ColumnName>,
    /// The document with the result.
    pub result:     DocumentName,
}
