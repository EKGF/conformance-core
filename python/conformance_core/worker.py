"""The base class of a worker: everything except the product."""
from __future__ import annotations

import json
import os
import sys
import threading
import time
import traceback
from collections.abc import Iterable
from pathlib import Path
from queue import SimpleQueue
from typing import ClassVar, Protocol, TextIO

from .answers import (
    AnyAnswer,
    ErrorKind,
    Facts,
    Nodes,
    ProductError,
    Report,
    Solutions,
    Unsupported,
    Written,
)
from .messages import PROTOCOL, Request, Task
from .questions import (
    ClosureQuestion,
    ConsistencyQuestion,
    DerivationQuestion,
    EntailmentQuestion,
    EvaluationQuestion,
    Iri,
    MediaType,
    MembershipQuestion,
    ProfileToken,
    QueryingQuestion,
    ReadingQuestion,
    ResultWritingQuestion,
    SamenessQuestion,
    UpdatingQuestion,
    ValidationQuestion,
    WritingQuestion,
)

# The time that the protocol gives a worker to end by itself.
END_SECONDS = 2.0
CHUNK_BYTES = 65536


class Channel(Protocol):
    """Lines to and from the runner, without their end."""

    def receive(self) -> str | None:
        """The next line, or None at the end."""

    def send(self, line: str) -> None:
        """Write a line at once."""


class Worker:
    """A product under test.

    Extend it, set the attributes, and write a method for each task that the product can do. A
    task without a method counts as not supported. One method can do more than one task:

        class MyEngine(Worker):
            product = "my-engine"
            version = "1.0"
            media_types = (MediaType("application/n-triples"),)

            def closure(self, question: PremiseQuestion) -> Facts:
                return Facts(my_engine.run(question.sources))

            consistency = entailment = closure

        if __name__ == "__main__":
            MyEngine.main()

    The constructor runs before the first question. Import the product and check its version there.
    Printing is safe: it goes to stderr.
    """

    product: ClassVar[str]
    """The name for the reports."""
    version: str
    """The version for the reports. The constructor can set it."""
    iri: ClassVar[Iri | None] = None
    """The address of the product."""
    semantics: ClassVar[tuple[ProfileToken, ...]] = ()
    """The meanings that it can reason with. Empty: ask me each time."""
    media_types: ClassVar[tuple[MediaType, ...]]
    """The formats that it reads."""

    def consistency(self, question: ConsistencyQuestion) -> AnyAnswer:
        """Do the facts contradict each other?"""
        raise NotImplementedError

    def entailment(self, question: EntailmentQuestion) -> AnyAnswer:
        """Does the goal follow?"""
        raise NotImplementedError

    def closure(self, question: ClosureQuestion) -> AnyAnswer:
        """What follows?"""
        raise NotImplementedError

    def reading(self, question: ReadingQuestion) -> AnyAnswer:
        """Is the document right?"""
        raise NotImplementedError

    def writing(self, question: WritingQuestion) -> AnyAnswer:
        """What does the document say after it was written in another format?"""
        raise NotImplementedError

    def sameness(self, question: SamenessQuestion) -> AnyAnswer:
        """Do both documents say the same?"""
        raise NotImplementedError

    def membership(self, question: MembershipQuestion) -> AnyAnswer:
        """Is each document in the profile?"""
        raise NotImplementedError

    def validation(self, question: ValidationQuestion) -> AnyAnswer:
        """Does the data conform to the shapes?"""
        raise NotImplementedError

    def derivation(self, question: DerivationQuestion) -> AnyAnswer:
        """Which new facts do the rules give?"""
        raise NotImplementedError

    def evaluation(self, question: EvaluationQuestion) -> AnyAnswer:
        """Which nodes does the expression give?"""
        raise NotImplementedError

    def querying(self, question: QueryingQuestion) -> AnyAnswer:
        """What does the query give?"""
        raise NotImplementedError

    def updating(self, question: UpdatingQuestion) -> AnyAnswer:
        """What is in the dataset after the update?"""
        raise NotImplementedError

    def result_writing(self, question: ResultWritingQuestion) -> AnyAnswer:
        """What does the query give, written in a format?"""
        raise NotImplementedError

    @classmethod
    def main(cls) -> None:
        """Answer the questions of the runner until there are no more."""
        channel = _StandardChannel()
        cls().serve(channel)

    def serve(self, channel: Channel, *, reraise: bool = False) -> None:
        """Answer the questions of a channel.

        With `reraise`, an exception of the product comes out after its answer was sent. That is for
        a debugger; the runner has its answer then, and there are no more questions.
        """
        channel.send(self._hello())
        while (line := channel.receive()) is not None:
            request = Request.parse(line)
            reply, error = self._answer(request)
            channel.send(reply)
            if reraise and error is not None:
                raise error

    @classmethod
    def _can(cls, task: Task) -> bool:
        return getattr(cls, task.method) is not getattr(Worker, task.method)

    def _hello(self) -> str:
        tasks = [task.value for task in Task if self._can(task)]
        if not tasks:
            raise TypeError(f"{type(self).__name__} has no method for any task")
        hello = {
            "protocol": PROTOCOL,
            "product": self.product,
            "version": self.version,
            "tasks": tasks,
            "semantics": list(self.semantics),
            "media_types": list(self.media_types),
        }
        if self.iri is not None:
            hello["iri"] = self.iri
        return json.dumps(hello)

    def _answer(self, request: Request) -> tuple[str, Exception | None]:
        try:
            answer = getattr(self, request.task.method)(request.question)
            match answer:
                case Facts() | Report() | Nodes() | Solutions():
                    _write_facts(request.facts, answer.statements)
                case Written(content):
                    request.facts.write_bytes(content)
            return request.reply(answer), None
        except Unsupported as error:
            return request.unsupported(str(error) or "no reason given"), None
        # A worker answers, whatever the product does. Only a crash gives no answer.
        except Exception as error:
            traceback.print_exc()
            match error:
                case ProductError(kind=kind):
                    return request.error(kind, str(error)), error
                case MemoryError() | RecursionError():
                    kind = ErrorKind.LIMIT
                case _:
                    kind = ErrorKind.INTERNAL
            return request.error(kind, f"{type(error).__name__}: {error}"), error


def _write_facts(path: Path, statements: Iterable[str]) -> None:
    with path.open("w", encoding="utf-8", newline="\n") as out:
        for statement in statements:
            out.write(statement.rstrip("\n"))
            out.write("\n")


class _StandardChannel:
    """Takes stdin and stdout for the protocol. The product gets an empty stdin, and stderr."""

    def __init__(self) -> None:
        # The copies are not passed on to processes that the product starts.
        questions = os.dup(0)
        self._output: TextIO = os.fdopen(os.dup(1), "w", encoding="utf-8", newline="\n")
        nothing = os.open(os.devnull, os.O_RDONLY)
        os.dup2(nothing, 0)
        os.close(nothing)
        os.dup2(2, 1)
        # Python would keep back what the product prints, and a crash would lose it.
        sys.stdout = sys.stderr
        self._lines: SimpleQueue[bytes | None] = SimpleQueue()
        threading.Thread(target=self._read, args=(questions,), daemon=True).start()

    def _read(self, questions: int) -> None:
        """Read in a thread of its own, and so see the end also while the product is computing.

        stdin ends when the runner is ready, or gone. Without this, a product that never stops
        would go on after somebody interrupts the runner. It works the same on every system.
        """
        rest = b""
        # No file object: at the end of Python it could wait for this thread.
        while chunk := os.read(questions, CHUNK_BYTES):
            *lines, rest = (rest + chunk).split(b"\n")
            for line in lines:
                self._lines.put(line)
        self._lines.put(None)
        time.sleep(END_SECONDS)
        os._exit(1)

    def receive(self) -> str | None:
        line = self._lines.get()
        return None if line is None else line.decode()

    def send(self, line: str) -> None:
        self._output.write(line + "\n")
        self._output.flush()
