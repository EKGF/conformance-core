"""The engine of RDFLib, for the queries and updates of the example suite."""
from __future__ import annotations

import rdflib
from rdflib import Dataset
from rdflib.plugins import sparql
from rdflib.query import Result

from conformance_core import QueryingQuestion, ResultWritingQuestion, UpdatingQuestion
from conformance_core.sparql import SparqlWorker


class ExampleSparql(SparqlWorker):
    """The base class reads and writes, so only the calls are left."""

    product = "example-sparql"
    version = rdflib.__version__
    # RDFLib has no exception of its own for a query that fails.
    failures = (Exception,)

    def __init__(self) -> None:
        # `FROM <x>` is a graph of the dataset, and not something to load from the web.
        sparql.SPARQL_LOAD_GRAPHS = False
        sparql.SPARQL_DEFAULT_GRAPH_UNION = False

    def query(
        self, dataset: Dataset, text: str, question: QueryingQuestion | ResultWritingQuestion
    ) -> Result:
        return dataset.query(text, base=question.query.base)

    def update(self, dataset: Dataset, text: str, question: UpdatingQuestion) -> None:
        dataset.update(text)


if __name__ == "__main__":
    ExampleSparql.main()
