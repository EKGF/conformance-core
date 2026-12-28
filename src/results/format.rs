//! The formats of results.

use {
    super::{Datatypes, FormatError, QueryResult},
    crate::{index::MediaType, rdf::ComparisonLimit},
};

/// A format of the W3C for the results of queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResultFormat {
    Json,
    Xml,
    Csv,
    Tsv,
}

impl ResultFormat {
    pub(crate) const CSV: &str = "text/csv";

    pub(crate) fn of(media_type: &MediaType) -> Option<Self> {
        match media_type.as_str() {
            "application/sparql-results+json" => Some(Self::Json),
            "application/sparql-results+xml" => Some(Self::Xml),
            Self::CSV => Some(Self::Csv),
            "text/tab-separated-values" => Some(Self::Tsv),
            _ => None,
        }
    }

    /// What a value in this format says about its datatype.
    pub(super) const fn datatypes(self) -> Datatypes {
        match self {
            Self::Csv => Datatypes::Lost,
            Self::Json | Self::Xml | Self::Tsv => Datatypes::Known,
        }
    }

    /// Reads a result in this format.
    pub(crate) fn read(
        self,
        content: &[u8],
        limit: ComparisonLimit,
    ) -> Result<QueryResult, FormatError> {
        let text = std::str::from_utf8(content)
            .map_err(|_| FormatError::wrong("it is not UTF-8"))?;
        match self {
            Self::Json => super::json::read(text, limit),
            Self::Xml => super::xml::read(text, limit),
            Self::Csv => super::csv::read(text, limit).map(QueryResult::Rows),
            Self::Tsv => super::tsv::read(text, limit).map(QueryResult::Rows),
        }
    }
}
