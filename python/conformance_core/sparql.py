"""The base class for a SPARQL product that works with datasets of RDFLib.

It reads the documents, calls the product, and gives the result back. The product brings RDFLib.
"""
from __future__ import annotations

from collections.abc import Iterable, Mapping
from typing import ClassVar, TypeAlias

from rdflib import Dataset, Graph, URIRef, Variable
from rdflib.graph import DATASET_DEFAULT_GRAPH_ID
from rdflib.plugin import PluginException
from rdflib.query import Result

from .answers import AnyAnswer, Facts, Solutions, Unsupported, Written
from .graphs import TermWriter, failure, read_into, triples
from .messages import Task
from .questions import (
    Document,
    GraphDocument,
    Iri,
    MediaType,
    QueryingQuestion,
    ResultWritingQuestion,
    StatementQuestion,
    UpdatingQuestion,
)
from .worker import Worker

Endpoints: TypeAlias = Mapping[Iri, Dataset]
"""What each endpoint asks."""
AnyQuery: TypeAlias = QueryingQuestion | ResultWritingQuestion
"""A question with a query."""


class SparqlWorker(Worker):
    """A product that does queries or updates on datasets of RDFLib.

    Write `query`, `update` or both, and list the exceptions that mean that a query or an update
    fails:

        class MySparql(SparqlWorker):
            product = "my-sparql"

            def __init__(self) -> None:
                import my_sparql

                self.sparql = my_sparql
                self.version = my_sparql.__version__
                self.failures = (my_sparql.QueryError,)

            def query(self, dataset, text, question):
                return self.sparql.query(dataset, text, base=question.query.base)

    Any other exception is an error of the product, also when a failure is expected. The product must
    not use the network, and must take the graphs of `FROM` from the dataset.
    """

    media_types: ClassVar[tuple[MediaType, ...]] = tuple(map(MediaType, (
        "text/turtle", "application/n-triples", "application/trig", "application/n-quads",
        "application/rdf+xml", "application/sparql-query", "application/sparql-update",
    )))
    failures: tuple[type[Exception], ...] = ()
    """What the product raises to say that a query or an update fails."""
    result_formats: ClassVar[Mapping[str, str]] = {
        "text/csv": "csv",
        "text/tab-separated-values": "tsv",
        "application/sparql-results+json": "json",
        "application/sparql-results+xml": "xml",
    }
    """The names in RDFLib of the formats for results."""

    def query(self, dataset: Dataset, text: str, question: AnyQuery) -> Result:
        """The result. The dataset has the default graph and the named graphs."""
        raise NotImplementedError

    def update(self, dataset: Dataset, text: str, question: UpdatingQuestion) -> None:
        """Change the dataset."""
        raise NotImplementedError

    def connect(self, endpoints: Endpoints) -> None:
        """Let `SERVICE` ask these datasets, and nothing else. It is called before each question.

        Without this method, a question with endpoints is not supported.
        """
        if endpoints:
            raise Unsupported("this worker has no endpoints for SERVICE")

    def read(self, documents: Iterable[GraphDocument]) -> Dataset:
        """Read a dataset. Literals stay as they are written: `"01"` does not become `"1"`."""
        dataset = Dataset()
        for item in documents:
            # A document that has named graphs brings its own names.
            is_whole = item.document.media_type in ("application/trig", "application/n-quads")
            name = DATASET_DEFAULT_GRAPH_ID if item.graph is None else URIRef(item.graph)
            read_into(dataset if is_whole else dataset.graph(name), item.document)
        return dataset

    def querying(self, question: QueryingQuestion) -> AnyAnswer:
        """Read, ask, and write the rows or the graph."""
        dataset = self._prepare(question)
        try:
            return _answer(self.query(dataset, _text(question.query), question))
        except self.failures as error:
            return failure(error)

    def result_writing(self, question: ResultWritingQuestion) -> AnyAnswer:
        """Read, ask, and let RDFLib or the product write the result."""
        if (name := self.result_formats.get(question.write_as)) is None:
            raise Unsupported(f"no name for {question.write_as}")
        dataset = self._prepare(question)
        try:
            result = self.query(dataset, _text(question.query), question)
            return Written(result.serialize(format=name) or b"")
        except PluginException as error:
            raise Unsupported(f"can't write {question.write_as}: {error}") from error
        except self.failures as error:
            return failure(error)

    def updating(self, question: UpdatingQuestion) -> AnyAnswer:
        """Read, change, and write everything that is there now."""
        dataset = self._prepare(question)
        try:
            self.update(dataset, _text(question.update), question)
        except self.failures as error:
            return failure(error)
        writer = TermWriter()
        return Facts(
            writer.line(fact, None if graph.identifier == DATASET_DEFAULT_GRAPH_ID
                        else graph.identifier)
            for graph in dataset.graphs() for fact in triples(graph)
        )

    def _prepare(self, question: StatementQuestion) -> Dataset:
        self.connect({item.endpoint: self.read(item.dataset) for item in question.services})
        return self.read(question.dataset)

    @classmethod
    def _can(cls, task: Task) -> bool:
        method = {
            Task.QUERYING: "query", Task.RESULT_WRITING: "query", Task.UPDATING: "update"
        }.get(task)
        if method is None:
            return super()._can(task)
        own = getattr(cls, method) is not getattr(SparqlWorker, method)
        return own or getattr(cls, task.method) is not getattr(SparqlWorker, task.method)


def _text(document: Document) -> str:
    # The line ends stay as they are: they can be a part of a string.
    return document.path.read_bytes().decode()


def _answer(result: Result) -> AnyAnswer:
    """Everything is read here, because RDFLib can raise an error at each row."""
    writer = TermWriter()
    if result.type == "ASK":
        return bool(result.askAnswer)
    if result.type in ("CONSTRUCT", "DESCRIBE"):
        return Facts([writer.line(fact) for fact in triples(result.graph or Graph())])
    columns = list(map(Variable, result.vars or ()))
    # Not the rows that a loop over the result gives: it leaves out those without any value.
    rows = [
        {str(column): writer.term(value) for column in columns
         if (value := row.get(column)) is not None}
        for row in result.bindings
    ]
    return Solutions(map(str, columns), rows)
