//! What must fit together in a check on a query or an update.

use {
    super::{Case, CheckQuestion, ExpectedAnswer, GraphDocument, ResultForm},
    crate::results::ResultFormat,
    std::{collections::HashSet, hash::Hash},
};

impl CheckQuestion {
    /// Whether the expected result is a file in CSV. CSV loses what kind of
    /// term a value is, so its rows can't be written as facts.
    pub(super) fn expects_csv(&self) -> bool {
        matches!(self, Self::WriteResult { write_as, .. }
            if write_as.as_str() == ResultFormat::CSV)
    }

    /// The first mistake in the parts of a query or an update.
    pub(super) fn statement_mistake(
        &self,
        case: &Case,
    ) -> Option<&'static str> {
        let statement = self.statement()?;
        let services = &statement.services;
        if !differ(services.iter().map(|service| &service.endpoint)) {
            return Some("an endpoint is there twice");
        }
        if !differ(&statement.requires) {
            return Some("a feature is required twice");
        }
        let datasets = services
            .iter()
            .map(|service| &service.dataset)
            .chain([&statement.dataset]);
        for dataset in datasets {
            if let Some(why) = dataset_mistake(dataset, case) {
                return Some(why);
            }
        }
        match self {
            Self::Query { expected, .. } => expected.mistake(),
            Self::Update { result, .. } => dataset_mistake(result, case),
            Self::WriteResult { expected, write_as, .. } => {
                match (ResultFormat::of(write_as), expected.form) {
                    (None, _) => {
                        Some(
                            "write_as must be the JSON, XML, CSV or TSV of \
                             query results",
                        )
                    },
                    (Some(_), ResultForm::Graph) => {
                        Some("the formats of query results have no graphs")
                    },
                    (
                        Some(ResultFormat::Csv | ResultFormat::Tsv),
                        ResultForm::Boolean,
                    ) => Some("CSV and TSV have no yes or no"),
                    _ => expected.mistake(),
                }
            },
            _ => None,
        }
    }
}

impl ExpectedAnswer {
    fn mistake(&self) -> Option<&'static str> {
        let rows = self.ordered || self.reduced || !self.calculated.is_empty();
        if rows && self.form != ResultForm::Solutions {
            Some("only rows can be ordered, reduced or calculated")
        } else if self.ordered && self.reduced {
            Some("the rows can't be ordered and reduced both")
        } else if differ(&self.calculated) {
            None
        } else {
            Some("a calculated column is there twice")
        }
    }
}

/// A document with graphs of its own can't be one graph.
fn dataset_mistake(
    dataset: &[GraphDocument],
    case: &Case,
) -> Option<&'static str> {
    let has_graphs = |graph: &GraphDocument| {
        case.document(&graph.document).is_some_and(|document| {
            document.media_type.as_str() == "application/trig"
        })
    };
    if !differ(dataset) {
        Some("a dataset has the same document twice for one graph")
    } else if dataset.iter().any(|g| g.graph.is_some() && has_graphs(g)) {
        Some("a document in TriG is a whole dataset, so its graph must be null")
    } else {
        None
    }
}

fn differ<T: Eq + Hash>(items: impl IntoIterator<Item = T>) -> bool {
    let mut seen = HashSet::new();
    items.into_iter().all(|item| seen.insert(item))
}
