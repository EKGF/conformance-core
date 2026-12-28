"""The answers that a worker can give."""
from __future__ import annotations

import json
from collections.abc import Iterable, Iterator, Mapping
from dataclasses import dataclass
from enum import Enum
from typing import TypeAlias

_RS = "http://www.w3.org/2001/sw/DataAccess/tests/result-set#"
_RDF_TYPE = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>"
_INTEGER = "<http://www.w3.org/2001/XMLSchema#integer>"


class Answer(Enum):
    """An answer without further details. Say honestly whether something is proven."""

    PROVED = "proved"
    """The goal follows."""
    REFUTED = "refuted"
    """It is certain that the goal does not follow."""
    NOT_DERIVED = "not-derived"
    """The product found no way to the goal. That proves nothing."""
    CONSISTENT = "consistent"
    """It is proven that there is no contradiction."""
    INCONSISTENT = "inconsistent"
    """There is a contradiction."""
    NONE_FOUND = "none-found"
    """The product found no contradiction. That proves nothing."""
    ACCEPTED = "accepted"
    """The document is right."""
    REFUSED = "refused"
    """The document is wrong."""
    SAME = "same"
    """Both documents say the same."""
    MEMBER = "member"
    """Each document is in the profile."""
    NOT_MEMBER = "not-member"
    """At least one document is not in the profile."""
    CONFORMS = "conforms"
    """The data conforms to the shapes. Only for a product without reports."""
    DOES_NOT_CONFORM = "does-not-conform"
    """The data does not conform to the shapes. Only for a product without reports."""


@dataclass(frozen=True, slots=True)
class Different:
    """The documents do not say the same."""

    reason: str


@dataclass(frozen=True, slots=True)
class Facts:
    """All facts, given and derived. The runner finds the answer in them.

    Each statement is one line of N-Triples or N-Quads, with its dot. The statements are written
    one by one, so a generator keeps the memory small.
    """

    statements: Iterable[str]
    contradiction: bool = False


@dataclass(frozen=True, slots=True)
class Report:
    """A validation report, as lines of N-Quads in the default graph.

    With the input in the graphs `urn:conformance:data` and `urn:conformance:shapes`, the judge can
    see whether the blank nodes are the right ones. `docs/reports.md` has the rules.
    """

    statements: Iterable[str]


@dataclass(frozen=True, slots=True)
class Nodes:
    """A list of nodes, as lines of N-Quads: the values of `rdf:_1`, `rdf:_2` and so on of a blank node."""

    statements: Iterable[str]


@dataclass(frozen=True, slots=True)
class Solutions:
    """The rows of a query, in the order of the product.

    Each row has the terms of the columns that have a value, as N-Triples writes them. The same label
    of a blank node means the same node in all rows. The rows are written one by one.
    """

    columns: Iterable[str]
    """All columns, also one that never has a value. Each has another name. Without `?`."""
    rows: Iterable[Mapping[str, str]]

    @property
    def statements(self) -> Iterator[str]:
        """The rows in the words of the W3C's tests, as lines of N-Triples."""
        # Nobody else uses these labels, so they are never those of a blank node in a row.
        table = "_:conformance-table"
        yield f"{table} {_RDF_TYPE} <{_RS}ResultSet> ."
        columns = set[str]()
        for column in self.columns:
            if column in columns:
                # Equal facts are one fact, so the runner could not see this.
                raise ValueError(f"the column {column!r} is there twice")
            columns.add(column)
            yield f"{table} <{_RS}resultVariable> {_string(column)} ."
        for number, values in enumerate(self.rows, 1):
            row = f"_:conformance-row-{number}"
            yield f"{table} <{_RS}solution> {row} ."
            yield f'{row} <{_RS}index> "{number}"^^{_INTEGER} .'
            for place, (column, value) in enumerate(values.items(), 1):
                cell = f"{row}-{place}"
                yield f"{row} <{_RS}binding> {cell} ."
                yield f"{cell} <{_RS}variable> {_string(column)} ."
                yield f"{cell} <{_RS}value> {value} ."


@dataclass(frozen=True, slots=True)
class Written:
    """A result in the format that the question asks for, exactly as the product writes it."""

    content: bytes


@dataclass(frozen=True, slots=True)
class Failure:
    """The product decided that the shapes, the rules or the expression can't be used, or that the
    query or the update fails.

    Never use this for an exception that nobody expected.
    """

    reason: str


AnyAnswer: TypeAlias = (
    Answer | bool | Different | Facts | Report | Nodes | Solutions | Written | Failure
)
"""What a method of a worker returns. True and False are the answers to `ASK`."""


class Unsupported(Exception):
    """Raise this for a question that the product does not claim to answer."""


class ErrorKind(Enum):
    """What went wrong in the product."""

    SYNTAX = "syntax"
    """The product says that a right document is wrong."""
    LIMIT = "limit"
    """The product met a limit of its own."""
    INTERNAL = "internal"
    """Anything else."""


class ProductError(Exception):
    """Raise this to say what kind of error it was. Any other exception is an internal error."""

    def __init__(self, kind: ErrorKind, reason: str) -> None:
        super().__init__(reason)
        self.kind = kind


def _string(text: str) -> str:
    # The escapes of JSON are also those of N-Triples, but not its two halves of one character.
    return json.dumps(text, ensure_ascii=False)
