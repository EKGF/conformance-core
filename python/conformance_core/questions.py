"""The questions that a worker gets. No question names the case or points to the right answer."""
from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
from typing import NewType

MediaType = NewType("MediaType", str)
"""A media type without parameters, such as `text/turtle`."""
ProfileToken = NewType("ProfileToken", str)
"""The name of a profile or of a semantics, such as `owl2-rl`."""
Iri = NewType("Iri", str)
"""An absolute IRI."""


@dataclass(frozen=True, slots=True)
class Document:
    """A document. Do not change the file."""

    path: Path
    media_type: MediaType
    base: Iri | None
    """The address for relative names in the document."""
    declared_encoding: str | None
    """What the document says about its encoding. The file is always in UTF-8."""


@dataclass(frozen=True, slots=True)
class Import:
    """A document that a premise imports. Never load anything from the web."""

    iri: Iri
    document: Document


@dataclass(frozen=True, slots=True, kw_only=True)
class Question:
    """What every question has."""

    profile: ProfileToken
    semantics: ProfileToken | None
    """None if the meaning plays no part."""
    recognized_datatypes: tuple[Iri, ...] | None
    """The datatypes that count, besides those that the semantics always requires. None if the semantics fixes them."""
    imports: tuple[Import, ...]
    missing_imports: tuple[Iri, ...] = ()
    """What import statements name, but the suite does not have. Go on without it."""


@dataclass(frozen=True, slots=True, kw_only=True)
class PremiseQuestion(Question):
    """A question about given facts. One method can answer all questions of this type."""

    premise: Document

    @property
    def sources(self) -> tuple[Document, ...]:
        """The premise and everything that it imports, each once. Blank nodes are local to each document."""
        return tuple(dict.fromkeys((self.premise, *(item.document for item in self.imports))))


@dataclass(frozen=True, slots=True, kw_only=True)
class ConsistencyQuestion(PremiseQuestion):
    """Do the facts contradict each other?"""


@dataclass(frozen=True, slots=True, kw_only=True)
class EntailmentQuestion(PremiseQuestion):
    """Does the goal follow?"""

    goal: Document | None
    """None if the worker reads no format that the goal has. Then only `Facts` can answer."""


@dataclass(frozen=True, slots=True, kw_only=True)
class ClosureQuestion(PremiseQuestion):
    """What follows?"""


@dataclass(frozen=True, slots=True, kw_only=True)
class ReadingQuestion(Question):
    """Is the document right?"""

    document: Document


@dataclass(frozen=True, slots=True, kw_only=True)
class WritingQuestion(Question):
    """Read the document, write it as `write_as`, and read that again. What does it say then?"""

    document: Document
    write_as: MediaType


@dataclass(frozen=True, slots=True, kw_only=True)
class SamenessQuestion(Question):
    """Do both documents say the same?"""

    first: Document
    second: Document


@dataclass(frozen=True, slots=True, kw_only=True)
class MembershipQuestion(Question):
    """Is each of the documents in this profile? Judge them one by one."""

    documents: tuple[Document, ...]
    member_of: ProfileToken


@dataclass(frozen=True, slots=True)
class Pointer:
    """The way to a node that may have no name."""

    start: Iri
    path: tuple[Iri, ...]
    """The predicates to follow from the start. Each step has exactly one value."""


@dataclass(frozen=True, slots=True, kw_only=True)
class ValidationQuestion(Question):
    """Does the data conform to the shapes? `imports` belong to the shapes."""

    data: Document
    shapes: Document
    """This can be the same document as the data. Read it once then, so that its blank nodes stay the same."""
    disallowed_severities: tuple[Iri, ...] | None
    """Results of these severities make the data not conform. None for what the standard says."""


@dataclass(frozen=True, slots=True, kw_only=True)
class DerivationQuestion(Question):
    """Which new facts do the rules give? `imports` belong to the rules."""

    data: Document
    rules: Document
    """This can be the same document as the data."""


@dataclass(frozen=True, slots=True, kw_only=True)
class EvaluationQuestion(Question):
    """Which nodes does the expression give? `imports` belong to the data."""

    data: Document
    expression: Pointer
    focus: Pointer | None
    scope: tuple[tuple[str, Pointer], ...]
    """The variables with their values."""


@dataclass(frozen=True, slots=True)
class GraphDocument:
    """A document of a dataset. More documents can belong to one graph: then they are merged."""

    graph: Iri | None
    """The name of the graph. None for the default graph, and for a document that is a whole dataset."""
    document: Document


@dataclass(frozen=True, slots=True)
class Service:
    """An endpoint for `SERVICE`."""

    endpoint: Iri
    dataset: tuple[GraphDocument, ...]
    """What the endpoint asks."""


@dataclass(frozen=True, slots=True, kw_only=True)
class StatementQuestion(Question):
    """What questions about a query and about an update have. Never use the network."""

    dataset: tuple[GraphDocument, ...]
    """`FROM <x>` in a query and `USING <x>` in an update mean the graph `x` of this dataset."""
    services: tuple[Service, ...]
    """An endpoint that is not here does not answer."""
    requires: tuple[Iri, ...]
    """Features that a product may leave out. Raise `Unsupported` if it has not all of them."""


@dataclass(frozen=True, slots=True, kw_only=True)
class QueryingQuestion(StatementQuestion):
    """What does the query give?"""

    query: Document


@dataclass(frozen=True, slots=True, kw_only=True)
class ResultWritingQuestion(StatementQuestion):
    """What does the query give, written as `write_as`?"""

    query: Document
    write_as: MediaType


@dataclass(frozen=True, slots=True, kw_only=True)
class UpdatingQuestion(StatementQuestion):
    """What is in the dataset after the update?"""

    update: Document
