"""The answers that a worker can give."""
from __future__ import annotations

from collections.abc import Iterable
from dataclasses import dataclass
from enum import Enum
from typing import TypeAlias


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
class Failure:
    """The product decided that the shapes, the rules or the expression can't be used.

    Never use this for an exception that nobody expected.
    """

    reason: str


AnyAnswer: TypeAlias = Answer | Different | Facts | Report | Nodes | Failure
"""What a method of a worker returns."""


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
