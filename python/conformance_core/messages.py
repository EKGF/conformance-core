"""The protocol: questions out of JSON, and answers into JSON. See `docs/process-protocol.md`."""
from __future__ import annotations

import json
from dataclasses import dataclass
from enum import Enum
from pathlib import Path
from typing import Any, TypeAlias

from .answers import Answer, AnyAnswer, Different, ErrorKind, Facts
from .questions import (
    ClosureQuestion,
    ConsistencyQuestion,
    Document,
    EntailmentQuestion,
    Import,
    MembershipQuestion,
    Question,
    ReadingQuestion,
    SamenessQuestion,
    WritingQuestion,
)

PROTOCOL = 1
"""The version of the protocol."""

Fields: TypeAlias = dict[str, Any]
"""A JSON object. Only this module looks into one."""


class Task(Enum):
    """A task. The value is also the name of the method of a worker."""

    CONSISTENCY = "consistency"
    ENTAILMENT = "entailment"
    CLOSURE = "closure"
    READING = "reading"
    WRITING = "writing"
    SAMENESS = "sameness"
    MEMBERSHIP = "membership"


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
            case Different(reason):
                fields = {"answer": "different", "reason": reason}
            case Facts(_, contradiction):
                fields = {"answer": "facts", "contradiction": contradiction}
            case _:
                raise TypeError(f"{self.task.value} must return an answer, not {answer!r}")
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


def _question(task: Task, fields: Fields) -> Question:
    datatypes = fields["recognized_datatypes"]
    common: Fields = {
        "profile": fields["profile"],
        "semantics": fields["semantics"],
        "recognized_datatypes": None if datatypes is None else tuple(datatypes),
        "imports": tuple(
            Import(item["iri"], _document(item["document"])) for item in fields["imports"]
        ),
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
