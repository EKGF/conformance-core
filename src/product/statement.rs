//! A query or an update as a product gets it.

use {super::Input, crate::index::IriText};

/// A query or an update, and what it works on.
#[derive(Debug, Clone)]
pub struct StatementInput {
    /// The text of the query or the update.
    pub text:     Input,
    /// The dataset. `FROM <x>` in a query means the graph `x` of this dataset.
    /// A product must not use the network.
    pub dataset:  Vec<GraphInput>,
    /// What the endpoints of `SERVICE` know.
    pub services: Vec<ServiceInput>,
    /// Features that a product may leave out, named by an address. If it does,
    /// it may answer that it doesn't support the question.
    pub requires: Vec<IriText>,
}

/// A document that is a graph of a dataset, or a whole dataset.
#[derive(Debug, Clone)]
pub struct GraphInput {
    /// The name of the graph. None for the default graph, and for a document
    /// with named graphs of its own.
    pub graph:    Option<IriText>,
    /// The document. More documents for one graph are merged, and their blank
    /// nodes stay apart.
    pub document: Input,
}

/// The data that an endpoint of `SERVICE` has.
#[derive(Debug, Clone)]
pub struct ServiceInput {
    /// The address in the query.
    pub endpoint: IriText,
    /// The dataset that the endpoint asks.
    pub dataset:  Vec<GraphInput>,
}

impl StatementInput {
    /// All documents, each as often as it has a role.
    pub(super) fn inputs(&self) -> Vec<&Input> {
        let services = self.services.iter().flat_map(|s| &s.dataset);
        let graphs = self.dataset.iter().chain(services);
        std::iter::once(&self.text)
            .chain(graphs.map(|graph| &graph.document))
            .collect()
    }
}
