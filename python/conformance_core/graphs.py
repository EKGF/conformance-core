"""What the classes for products with graphs of RDFLib share: reading documents and writing terms."""
from __future__ import annotations

from collections.abc import Iterator
from typing import ClassVar, TypeAlias

import rdflib
from rdflib import BNode, Dataset, Graph, Literal, URIRef
from rdflib.term import Node

from .answers import ErrorKind, Failure, ProductError, Unsupported
from .questions import Document

Triple: TypeAlias = tuple[Node, Node, Node]

# RDFLib knows the media types too, but not each library that stands in for it does.
_NAMES = {
    "text/turtle": "turtle",
    "application/n-triples": "nt",
    "application/trig": "trig",
    "application/n-quads": "nquads",
    "application/rdf+xml": "xml",
}


def read_into(graph: Graph, document: Document) -> None:
    """Read a document. Literals stay as they are written: `"01"` does not become `"1"`."""
    before = rdflib.NORMALIZE_LITERALS
    rdflib.NORMALIZE_LITERALS = False
    try:
        name = _NAMES.get(document.media_type, document.media_type)
        graph.parse(document.path, format=name, publicID=document.base)
    except Exception as error:
        raise ProductError(ErrorKind.SYNTAX, f"{type(error).__name__}: {error}") from error
    finally:
        rdflib.NORMALIZE_LITERALS = before


def triples(graph: Graph) -> Iterator[Triple]:
    """The facts of a graph, or of all graphs of a dataset."""
    if isinstance(graph, Dataset):
        yield from dict.fromkeys(fact[:3] for fact in graph.quads((None, None, None, None)))
    else:
        yield from graph.triples((None, None, None))


def failure(error: Exception) -> Failure:
    """What to say when the product decided that it can't go on."""
    if isinstance(error, Unsupported | ProductError):
        # A worker whose failures are all exceptions still says these two itself.
        raise error
    return Failure(f"{type(error).__name__}: {error}")


class TermWriter:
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

    def line(self, fact: Triple, graph: Node | None = None) -> str:
        """A fact, with its dot."""
        terms = (*fact, graph) if graph is not None else fact
        return " ".join((*map(self.term, terms), "."))

    def term(self, term: Node) -> str:
        """The term as N-Quads writes it."""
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
                return text if term.datatype is None else f"{text}^^{self.term(term.datatype)}"
        names = ("subject", "predicate", "object")
        parts = [part for name in names if isinstance(part := getattr(term, name, None), Node)]
        if len(parts) == len(names):
            return f"<<( {' '.join(self.term(part) for part in parts)} )>>"
        raise TypeError(f"{term!r} can't be written as N-Quads")
