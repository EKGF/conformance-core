"""The base class of a worker, without a runner."""
from __future__ import annotations

import json
import subprocess
import sys
import threading
import time
from pathlib import Path
from typing import Any

import pytest
from conftest import Folder

from conformance_core import (
    Answer,
    AnyAnswer,
    DerivationQuestion,
    Different,
    EntailmentQuestion,
    ErrorKind,
    EvaluationQuestion,
    Facts,
    Failure,
    Iri,
    MediaType,
    MembershipQuestion,
    Nodes,
    Pointer,
    ProductError,
    ReadingQuestion,
    Report,
    SamenessQuestion,
    Unsupported,
    ValidationQuestion,
    Worker,
    WritingQuestion,
)

DOCUMENT = {"path": "/x.nt", "media_type": "a/b", "base": None, "declared_encoding": None}


class Lines:
    """A channel that is a list."""

    def __init__(self, *lines: str) -> None:
        self.waiting = list(lines)
        self.sent: list[dict[str, Any]] = []

    def receive(self) -> str | None:
        return self.waiting.pop(0) if self.waiting else None

    def send(self, line: str) -> None:
        self.sent.append(json.loads(line))


def request(task: str, facts: Path = Path("/unused"), **fields: Any) -> str:
    return json.dumps({
        "id": 7, "task": task, "profile": "owl2-rl", "semantics": None,
        "recognized_datatypes": None, "premise": None, "goal": None, "documents": [], "write_as": None, "member_of": None, "imports": [],
        "facts": str(facts), **fields,
    })


class Fixed(Worker):
    """Gives, or raises, what the test wants."""

    product = "fixed"
    version = "1"
    media_types = (MediaType("a/b"),)

    def __init__(self, answer: Any) -> None:
        self.answer = answer
        self.question: Any = None

    def any(self, question: Any) -> AnyAnswer:
        self.question = question
        if isinstance(self.answer, Exception):
            raise self.answer
        return self.answer  # type: ignore[no-any-return]

    entailment = reading = writing = sameness = membership = any
    validation = derivation = evaluation = any


def ask(answer: Any, line: str) -> tuple[Any, dict[str, Any]]:
    worker, channel = Fixed(answer), Lines(line)
    worker.serve(channel)
    _, reply = channel.sent
    return worker.question, reply


def test_the_first_line_names_only_the_tasks_with_a_method() -> None:
    channel = Lines()
    Fixed(None).serve(channel)
    assert channel.sent == [{
        "protocol": 1, "product": "fixed", "version": "1",
        "tasks": ["entailment", "reading", "writing", "sameness", "membership", "validation",
                  "derivation", "evaluation"],
        "semantics": [], "media_types": ["a/b"],
    }]


def test_a_worker_without_tasks_is_a_mistake() -> None:
    class Empty(Worker):
        product = "empty"

    with pytest.raises(TypeError, match="no method for any task"):
        Empty().serve(Lines())


@pytest.mark.parametrize(("answer", "expected"), [
    (Answer.PROVED, {"answer": "proved"}),
    (Answer.DOES_NOT_CONFORM, {"answer": "does-not-conform"}),
    (Failure("no list"), {"answer": "failure", "reason": "no list"}),
    (Different("one more"), {"answer": "different", "reason": "one more"}),
    (Unsupported("later"), {"answer": "unsupported", "reason": "later"}),
    (Unsupported(), {"answer": "unsupported", "reason": "no reason given"}),
    (ProductError(ErrorKind.SYNTAX, "line 1"),
     {"answer": "error", "error": "syntax", "reason": "line 1"}),
    (KeyError("x"), {"answer": "error", "error": "internal", "reason": "KeyError: 'x'"}),
    (RecursionError("deep"),
     {"answer": "error", "error": "limit", "reason": "RecursionError: deep"}),
    (None, {"answer": "error", "error": "internal",
            "reason": "TypeError: entailment must return an answer, not None"}),
])
def test_each_answer_has_its_line(answer: Any, expected: dict[str, Any]) -> None:
    _, reply = ask(answer, request("entailment", premise=DOCUMENT))
    assert reply == {"id": 7} | expected


def test_facts_are_written_one_by_one(tmp_path: Path) -> None:
    file = tmp_path / "facts"
    lines = (line for line in ["<a:a> <a:b> \"\u00e9\" .", "<a:a> <a:b> <a:c> .\n"])
    _, reply = ask(Facts(lines, True), request("entailment", file, premise=DOCUMENT))
    assert reply == {"id": 7, "answer": "facts", "contradiction": True}
    assert file.read_bytes() == "<a:a> <a:b> \"\u00e9\" .\n<a:a> <a:b> <a:c> .\n".encode()


@pytest.mark.parametrize(("answer", "name"), [(Report, "report"), (Nodes, "nodes")])
def test_a_report_and_nodes_are_written_too(tmp_path: Path, answer: Any, name: str) -> None:
    file = tmp_path / "facts"
    _, reply = ask(answer(["_:a <a:b> <a:c> ."]), request("entailment", file, premise=DOCUMENT))
    assert reply == {"id": 7, "answer": name}
    assert file.read_text("utf-8") == "_:a <a:b> <a:c> .\n"


def test_the_questions_about_shapes_and_rules() -> None:
    other = DOCUMENT | {"path": "/y.nt"}
    question, _ = ask(Answer.CONFORMS, request(
        "validation", data=DOCUMENT, shapes=other, disallowed_severities=None,
        missing_imports=["a:m"],
    ))
    assert isinstance(question, ValidationQuestion)
    assert (question.data.path, question.shapes.path) == (Path("/x.nt"), Path("/y.nt"))
    assert (question.disallowed_severities, question.missing_imports) == (None, ("a:m",))
    question, _ = ask(Answer.CONFORMS, request(
        "validation", data=DOCUMENT, shapes=other, disallowed_severities=["a:s"]
    ))
    assert (question.disallowed_severities, question.missing_imports) == (("a:s",), ())
    question, _ = ask(Facts([]), request("derivation", data=DOCUMENT, rules=other))
    assert isinstance(question, DerivationQuestion)
    assert question.rules.path == Path("/y.nt")
    pointer = {"start": "a:t", "path": ["a:p", "a:q"]}
    for focus in (None, pointer):
        question, _ = ask(Nodes([]), request(
            "evaluation", data=DOCUMENT, expression=pointer, focus=focus,
            scope=[{"name": "x", "value": pointer}],
        ))
        assert isinstance(question, EvaluationQuestion)
        wanted = Pointer(Iri("a:t"), (Iri("a:p"), Iri("a:q")))
        assert question.expression == wanted
        assert question.focus == (None if focus is None else wanted)
        assert question.scope == (("x", wanted),)


def test_each_task_has_its_question() -> None:
    imports = [{"iri": "a:i", "document": DOCUMENT}]
    question, _ = ask(Answer.PROVED, request(
        "entailment", premise=DOCUMENT, goal=DOCUMENT, imports=imports
    ))
    assert isinstance(question, EntailmentQuestion)
    assert question.goal is not None
    # The import leads back to the premise, so there is only one document to read.
    assert [source.path for source in question.sources] == [Path("/x.nt")]
    imports.append({"iri": "a:j", "document": DOCUMENT | {"path": "/y.nt"}})
    question, _ = ask(Answer.PROVED, request("entailment", premise=DOCUMENT, imports=imports))
    assert [source.path for source in question.sources] == [Path("/x.nt"), Path("/y.nt")]
    assert question.recognized_datatypes is None
    for datatypes in ([], ["a:d"]):
        question, _ = ask(Answer.PROVED, request(
            "entailment", premise=DOCUMENT, recognized_datatypes=datatypes
        ))
        assert question.recognized_datatypes == tuple(datatypes)
    question, _ = ask(Answer.ACCEPTED, request("reading", documents=[DOCUMENT]))
    assert isinstance(question, ReadingQuestion)
    question, _ = ask(Facts([]), request("writing", documents=[DOCUMENT], write_as="a/c"))
    assert isinstance(question, WritingQuestion)
    assert question.write_as == "a/c"
    question, _ = ask(Answer.SAME, request("sameness", documents=[DOCUMENT, DOCUMENT]))
    assert isinstance(question, SamenessQuestion)
    question, _ = ask(Answer.MEMBER, request(
        "membership", documents=[DOCUMENT], member_of="owl2-el"
    ))
    assert isinstance(question, MembershipQuestion)
    assert question.member_of == "owl2-el"


def test_whatever_the_product_prints_goes_to_stderr(folder: Folder) -> None:
    folder.worker(
        "print('python'); os.write(1, b'below python\\n'); "
        "subprocess.run([sys.executable, '-c', 'print(\"a child\")'], check=True); "
        "assert sys.stdin.read() == ''; return Answer.PROVED",
        before="print('at the start')",
    )
    # stdin stays open. A product that could read it would wait for ever, until the timer.
    with subprocess.Popen(
        [sys.executable, "example_class.py"], cwd=folder.path, encoding="utf-8",
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
    ) as process:
        assert process.stdin and process.stdout and process.stderr
        timer = threading.Timer(20, process.kill)
        timer.start()
        # A long question can arrive in pieces.
        question = request("entailment", premise=DOCUMENT) + "\n"
        for piece in (question[:40], question[40:]):
            process.stdin.write(piece)
            process.stdin.flush()
            time.sleep(0.3)
        lines = [process.stdout.readline(), process.stdout.readline()]
        process.stdin.close()
        rest, errors = process.stdout.read(), process.stderr.read()
        timer.cancel()
    assert rest == ""
    hello, reply = map(json.loads, lines)
    assert (hello["product"], reply["answer"]) == ("trouble", "proved")
    for text in ("at the start", "python", "below python", "a child"):
        assert text in errors.splitlines()


RUNNER = """
import subprocess, sys
worker = subprocess.Popen([sys.executable, 'example_class.py'], stdin=subprocess.PIPE,
                          stdout=subprocess.DEVNULL)
worker.stdin.write(sys.argv[1].encode())
worker.stdin.flush()
worker.wait()
"""


def test_a_worker_that_hangs_ends_with_its_runner(folder: Folder) -> None:
    folder.worker("print('computing'); time.sleep(60)")
    question = request("entailment", premise=DOCUMENT) + "\n"
    # The worker has the same stderr as the runner, so that ends when both are gone.
    with subprocess.Popen(
        [sys.executable, "-c", RUNNER, question],
        cwd=folder.path, stderr=subprocess.PIPE, encoding="utf-8",
    ) as runner:
        assert runner.stderr is not None
        assert runner.stderr.readline() == "computing\n"
        started = time.monotonic()
        runner.kill()
        runner.stderr.read()
    assert time.monotonic() - started < 30
