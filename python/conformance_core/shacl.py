"""The base class for a SHACL product that works with graphs of RDFLib.

It reads the documents, calls the product, and gives the result back together with the input. The
product brings RDFLib; nothing else in this package needs it.
"""
from __future__ import annotations

from collections.abc import Iterable, Iterator, Mapping
from typing import ClassVar, TypeAlias

import rdflib
from rdflib import BNode, Dataset, Graph, Literal, URIRef
from rdflib.namespace import RDF
from rdflib.term import Node

from .answers import Answer, AnyAnswer, ErrorKind, Facts, Failure, Nodes, ProductError, Report
from .messages import Task
from .questions import (
    DerivationQuestion,
    Document,
    EvaluationQuestion,
    Iri,
    MediaType,
    Pointer,
    Question,
    ValidationQuestion,
)
from .worker import Worker

Triple: TypeAlias = tuple[Node, Node, Node]

DATA = URIRef("urn:conformance:data")
"""The graph with the data that was read."""
SHAPES = URIRef("urn:conformance:shapes")
"""The graph with the shapes or the rules, if they are another document."""


class ShaclWorker(Worker):
    """A product that validates, applies rules or evaluates node expressions on graphs of RDFLib.

    Write one or more of the methods `validate`, `infer` and `evaluate`, and list the exceptions
    that mean that the shapes, the rules or the expression can't be used:

        class MyShacl(ShaclWorker):
            product = "my-shacl"

            def __init__(self) -> None:
                import my_shacl

                self.shacl = my_shacl
                self.version = my_shacl.__version__
                self.failures = (my_shacl.ShapeLoadError,)

            def validate(self, data, shapes, question):
                return self.shacl.validate(data, shapes).report

    Any other exception is an error of the product, also when a failure is expected.
    """

    media_types: ClassVar[tuple[MediaType, ...]] = (
        MediaType("text/turtle"),
        MediaType("application/n-triples"),
    )
    failures: tuple[type[Exception], ...] = ()
    """What `validate`, `infer` and `evaluate` raise to say that the input can't be used."""

    def validate(
        self, data: Graph, shapes: Graph, question: ValidationQuestion
    ) -> Graph | bool | Exception:
        """The report, or only whether the data conforms.

        If the shapes are in the document with the data and import nothing, both graphs are the same
        object. An exception that is returned counts as one that is raised.
        """
        raise NotImplementedError

    def infer(self, data: Graph, rules: Graph, question: DerivationQuestion) -> Graph:
        """The new facts. The given ones may be there too; they are taken out."""
        raise NotImplementedError

    def evaluate(
        self,
        data: Graph,
        expression: Node,
        focus: Node | None,
        scope: Mapping[str, Node],
        question: EvaluationQuestion,
    ) -> Iterable[Node]:
        """The nodes that the expression gives, in their order."""
        raise NotImplementedError

    def read(self, document: Document) -> Graph:
        """Read a document. Literals stay as they are written: `"01"` does not become `"1"`."""
        before = rdflib.NORMALIZE_LITERALS
        rdflib.NORMALIZE_LITERALS = False
        try:
            return Graph().parse(
                document.path, format=document.media_type, publicID=document.base
            )
        except Exception as error:
            raise ProductError(ErrorKind.SYNTAX, f"{type(error).__name__}: {error}") from error
        finally:
            rdflib.NORMALIZE_LITERALS = before

    def validation(self, question: ValidationQuestion) -> AnyAnswer:
        """Read, validate, and write the report with the input."""
        given = _Input(self, question, question.data, question.shapes)
        try:
            result = self.validate(given.data, given.second, question)
            if isinstance(result, Exception):
                raise result
        except self.failures as error:
            return _failure(error)
        if isinstance(result, bool):
            return Answer.CONFORMS if result else Answer.DOES_NOT_CONFORM
        return Report(given.with_result(_triples(result)))

    def derivation(self, question: DerivationQuestion) -> AnyAnswer:
        """Read, apply the rules, and write what is new with the input."""
        given = _Input(self, question, question.data, question.rules)
        try:
            result = self.infer(given.data, given.second, question)
        except self.failures as error:
            return _failure(error)
        known = set(given.own_data)
        return Facts(given.with_result(fact for fact in _triples(result) if fact not in known))

    def evaluation(self, question: EvaluationQuestion) -> AnyAnswer:
        """Read, find the expression, and write its nodes with the input."""
        given = _Input(self, question, question.data, question.data)
        data = given.data
        expression = _follow(data, question.expression)
        focus = None if question.focus is None else _follow(data, question.focus)
        scope = {name: _follow(data, value) for name, value in question.scope}
        try:
            nodes = list(self.evaluate(data, expression, focus, scope, question))
        except self.failures as error:
            return _failure(error)
        found = BNode()
        return Nodes(given.with_result(
            (found, RDF[f"_{place}"], node) for place, node in enumerate(nodes, 1)
        ))

    @classmethod
    def _can(cls, task: Task) -> bool:
        method = {
            Task.VALIDATION: "validate", Task.DERIVATION: "infer", Task.EVALUATION: "evaluate"
        }.get(task)
        if method is None:
            return super()._can(task)
        own = getattr(cls, method) is not getattr(ShaclWorker, method)
        return own or getattr(cls, task.value) is not getattr(ShaclWorker, task.value)


class _Input:
    """What a question gives to the product, and what was in its documents before the product ran."""

    def __init__(
        self, worker: ShaclWorker, question: Question, data: Document, second: Document
    ) -> None:
        self.data = worker.read(data)
        self.own_data = list(_triples(self.data))
        # One document is read once, so that its blank nodes stay the same.
        self.is_one = (data.path, data.base) == (second.path, second.base)
        self.second = self.data if self.is_one else worker.read(second)
        self._own_second = [] if self.is_one else list(_triples(self.second))
        if question.imports:
            self._add_imports(worker, question, second)

    def _add_imports(self, worker: ShaclWorker, question: Question, second: Document) -> None:
        """The product gets the imports too. They are not a part of what is given back."""
        together = Graph()
        _add_graph(together, self.second)
        others = dict.fromkeys(item.document for item in question.imports)
        for document in others:
            if (document.path, document.base) != (second.path, second.base):
                _add_graph(together, worker.read(document))
        self.second = together
        if isinstance(question, EvaluationQuestion):
            self.data = together

    def with_result(self, result: Iterable[Triple]) -> Iterator[str]:
        """The lines for the runner."""
        writer = _Writer()
        yield from (writer.line(fact) for fact in result)
        yield from (writer.line(fact, DATA) for fact in self.own_data)
        yield from (writer.line(fact, SHAPES) for fact in self._own_second)


class _Writer:
    """Writes N-Quads. Each blank node has one label in the whole file, and none is lost or shared.

    RDFLib 7 has no terms of RDF 1.2. A library that adds them says so with the attribute `direction`
    of a literal, and with `subject`, `predicate` and `object` of a triple term.
    """

    _ESCAPES: ClassVar[dict[int, str]] = {
        ord("\\"): "\\\\", ord('"'): '\\"', ord("\n"): "\\n", ord("\r"): "\\r", ord("\t"): "\\t",
    }
    _IRI_ESCAPES: ClassVar[dict[int, str]] = {
        code: f"\\u{code:04X}" for code in (*range(0x21), *map(ord, '<>"{}|^`\\'))
    }

    def __init__(self) -> None:
        self._labels: dict[BNode, str] = {}

    def line(self, fact: Triple, graph: URIRef | None = None) -> str:
        terms = (*fact, graph) if graph is not None else fact
        return " ".join((*map(self._term, terms), "."))

    def _term(self, term: Node) -> str:
        match term:
            case BNode():
                return self._labels.setdefault(term, f"_:b{len(self._labels)}")
            case URIRef():
                return f"<{term.translate(self._IRI_ESCAPES)}>"
            case Literal():
                text = f'"{term.translate(self._ESCAPES)}"'
                if term.language:
                    direction = getattr(term, "direction", None)
                    return f"{text}@{term.language}" + (f"--{direction}" if direction else "")
                return text if term.datatype is None else f"{text}^^{self._term(term.datatype)}"
        names = ("subject", "predicate", "object")
        parts = [part for name in names if isinstance(part := getattr(term, name, None), Node)]
        if len(parts) == len(names):
            return f"<<( {' '.join(self._term(part) for part in parts)} )>>"
        raise TypeError(f"{term!r} can't be written as N-Quads")


def _add_graph(together: Graph, more: Graph) -> None:
    """Add the facts, and the prefixes too: some products use them in SPARQL."""
    for prefix, namespace in more.namespaces():
        together.bind(prefix, namespace, override=False)
    for fact in _triples(more):
        together.add(fact)


def _triples(graph: Graph) -> Iterator[Triple]:
    """The facts of a graph, or of all graphs of a dataset."""
    if isinstance(graph, Dataset):
        yield from dict.fromkeys(fact[:3] for fact in graph.quads((None, None, None, None)))
    else:
        yield from graph.triples((None, None, None))


def _follow(data: Graph, pointer: Pointer) -> Node:
    node: Node = URIRef(pointer.start)
    for predicate in pointer.path:
        node = _only(data, node, predicate)
    return node


def _only(data: Graph, node: Node, predicate: Iri) -> Node:
    values = list(data.objects(node, URIRef(predicate)))
    if len(values) != 1:
        raise LookupError(f"{node} has {len(values)} values of {predicate}, not 1")
    return values[0]


def _failure(error: Exception) -> Failure:
    return Failure(f"{type(error).__name__}: {error}")
