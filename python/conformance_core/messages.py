"""The protocol: questions out of JSON, and answers into JSON. See `docs/process-protocol.md`."""
from __future__ import annotations

import json
from dataclasses import dataclass
from enum import Enum
from pathlib import Path
from typing import Any, TypeAlias

from .answers import (
    Answer,
    AnyAnswer,
    Different,
    ErrorKind,
    Facts,
    Failure,
    Nodes,
    Report,
    Solutions,
    Written,
)
from .questions import (
    ClosureQuestion,
    ConsistencyQuestion,
    DerivationQuestion,
    Document,
    EntailmentQuestion,
    EvaluationQuestion,
    GraphDocument,
    Import,
    MembershipQuestion,
    Pointer,
    QueryingQuestion,
    Question,
    ReadingQuestion,
    ResultWritingQuestion,
    SamenessQuestion,
    Service,
    UpdatingQuestion,
    ValidationQuestion,
    WritingQuestion,
)

PROTOCOL = 1
"""The version of the protocol."""

Fields: TypeAlias = dict[str, Any]
"""A JSON object. Only this module looks into one."""


class Task(Enum):
    """A task, with its name in the protocol."""

    CONSISTENCY = "consistency"
    ENTAILMENT = "entailment"
    CLOSURE = "closure"
    READING = "reading"
    WRITING = "writing"
    SAMENESS = "sameness"
    MEMBERSHIP = "membership"
    VALIDATION = "validation"
    DERIVATION = "derivation"
    EVALUATION = "evaluation"
    QUERYING = "querying"
    UPDATING = "updating"
    RESULT_WRITING = "result-writing"

    @property
    def method(self) -> str:
        """The name of the method of a worker."""
        return self.value.replace("-", "_")


@dataclass(frozen=True, slots=True)
class Request:
    """A question, with what is only for the channel."""

    id: int
    task: Task
    question: Question
    facts: Path

    @classmethod
    def parse(cls, line: str) -> Request:
        """Read a line of the runner."""
        fields = json.loads(line)
        task = Task(fields["task"])
        return cls(fields["id"], task, _question(task, fields), Path(fields["facts"]))

    def reply(self, answer: AnyAnswer) -> str:
        """The line for an answer. Facts must be in their file by now."""
        fields: Fields
        match answer:
            case Answer():
                fields = {"answer": answer.value}
            case bool():
                fields = {"answer": "boolean", "value": answer}
            case Different(reason):
                fields = {"answer": "different", "reason": reason}
            case Facts(_, contradiction):
                fields = {"answer": "facts", "contradiction": contradiction}
            case Report():
                fields = {"answer": "report"}
            case Nodes():
                fields = {"answer": "nodes"}
            case Solutions():
                fields = {"answer": "solutions"}
            case Written():
                fields = {"answer": "result"}
            case Failure(reason):
                fields = {"answer": "failure", "reason": reason}
            case _:
                raise TypeError(f"{self.task.method} must return an answer, not {answer!r}")
        return self._line(fields)

    def unsupported(self, reason: str) -> str:
        """The line that says that the product does not do this."""
        return self._line({"answer": "unsupported", "reason": reason})

    def error(self, kind: ErrorKind, reason: str) -> str:
        """The line for an error of the product."""
        return self._line({"answer": "error", "error": kind.value, "reason": reason})

    def _line(self, fields: Fields) -> str:
        return json.dumps({"id": self.id, **fields})


def _document(fields: Fields) -> Document:
    return Document(
        path=Path(fields["path"]),
        media_type=fields["media_type"],
        base=fields["base"],
        declared_encoding=fields["declared_encoding"],
    )


def _pointer(fields: Fields) -> Pointer:
    return Pointer(fields["start"], tuple(fields["path"]))


def _dataset(items: list[Fields]) -> tuple[GraphDocument, ...]:
    return tuple(GraphDocument(item["graph"], _document(item["document"])) for item in items)


def _statement(fields: Fields) -> Fields:
    """What questions about a query and about an update have."""
    return {
        "dataset": _dataset(fields["dataset"]),
        "services": tuple(
            Service(item["endpoint"], _dataset(item["dataset"])) for item in fields["services"]
        ),
        "requires": tuple(fields["requires"]),
    }


def _question(task: Task, fields: Fields) -> Question:
    datatypes = fields["recognized_datatypes"]
    common: Fields = {
        "profile": fields["profile"],
        "semantics": fields["semantics"],
        "recognized_datatypes": None if datatypes is None else tuple(datatypes),
        "imports": tuple(
            Import(item["iri"], _document(item["document"])) for item in fields["imports"]
        ),
        # The field is only there when something is missing.
        "missing_imports": tuple(fields.get("missing_imports", ())),
    }
    documents = tuple(_document(item) for item in fields["documents"])
    match task:
        case Task.CONSISTENCY:
            return ConsistencyQuestion(premise=_document(fields["premise"]), **common)
        case Task.CLOSURE:
            return ClosureQuestion(premise=_document(fields["premise"]), **common)
        case Task.ENTAILMENT:
            goal = fields["goal"]
            return EntailmentQuestion(
                premise=_document(fields["premise"]),
                goal=None if goal is None else _document(goal),
                **common,
            )
        case Task.READING:
            (document,) = documents
            return ReadingQuestion(document=document, **common)
        case Task.WRITING:
            (document,) = documents
            return WritingQuestion(document=document, write_as=fields["write_as"], **common)
        case Task.SAMENESS:
            first, second = documents
            return SamenessQuestion(first=first, second=second, **common)
        case Task.MEMBERSHIP:
            return MembershipQuestion(
                documents=documents, member_of=fields["member_of"], **common
            )
        case Task.VALIDATION:
            severities = fields["disallowed_severities"]
            return ValidationQuestion(
                data=_document(fields["data"]),
                shapes=_document(fields["shapes"]),
                disallowed_severities=None if severities is None else tuple(severities),
                **common,
            )
        case Task.DERIVATION:
            return DerivationQuestion(
                data=_document(fields["data"]), rules=_document(fields["rules"]), **common
            )
        case Task.EVALUATION:
            focus = fields["focus"]
            return EvaluationQuestion(
                data=_document(fields["data"]),
                expression=_pointer(fields["expression"]),
                focus=None if focus is None else _pointer(focus),
                scope=tuple((item["name"], _pointer(item["value"])) for item in fields["scope"]),
                **common,
            )
        case Task.QUERYING:
            return QueryingQuestion(
                query=_document(fields["query"]), **_statement(fields), **common
            )
        case Task.RESULT_WRITING:
            return ResultWritingQuestion(
                query=_document(fields["query"]), write_as=fields["write_as"],
                **_statement(fields), **common,
            )
        case Task.UPDATING:
            return UpdatingQuestion(
                update=_document(fields["update"]), **_statement(fields), **common
            )
