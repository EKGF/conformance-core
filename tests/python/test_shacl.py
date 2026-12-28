"""The base class for a SHACL product that works with graphs of RDFLib."""
from __future__ import annotations

import json
from pathlib import Path
from typing import Any

import pytest
import rdflib
from conftest import Folder
from rdflib import BNode, Dataset, Graph, Literal, URIRef
from test_worker import Lines, request

from conformance_core import (
    ErrorKind,
    EvaluationQuestion,
    ProductError,
    Unsupported,
    ValidationQuestion,
)
from conformance_core.shacl import DATA, SHAPES, ShaclWorker

A = URIRef("a:a")
RESULTS = """
[[run]]
name = "{profile}"
suite = "suite"
profile = "{profile}"
worker = "example_shacl.py"
"""


class BadShapes(Exception):
    """What means failure."""


class Fixed(ShaclWorker):
    """Gives, or raises, what the test wants."""

    product = "fixed"
    version = "1"
    failures = (BadShapes,)

    def __init__(self, answer: Any) -> None:
        self.answer = answer
        self.given: list[Any] = []

    def any(self, *given: Any) -> Any:
        self.given = list(given)
        if isinstance(self.answer, Exception):
            raise self.answer
        return self.answer(*given) if callable(self.answer) else self.answer

    validate = infer = evaluate = any  # type: ignore[assignment]


def document(path: Path, content: str, base: str | None = "http://example.org/") -> dict[str, Any]:
    path.write_text(content, encoding="utf-8")
    return {"path": str(path), "media_type": "text/turtle", "base": base, "declared_encoding": None}


def ask(folder: Path, answer: Any, task: str, **fields: Any) -> tuple[Fixed, dict[str, Any], Dataset]:
    """The worker, its answer, and the file that it wrote."""
    file = folder / "facts"
    worker, channel = Fixed(answer), Lines(request(task, file, **fields))
    worker.serve(channel)
    written = Dataset()
    if file.exists():
        rdflib.NORMALIZE_LITERALS = False
        try:
            written.parse(file, format="nquads")
        finally:
            rdflib.NORMALIZE_LITERALS = True
    return worker, channel.sent[1], written


def validate(folder: Path, answer: Any, data: str, shapes: str | None, **fields: Any) -> Any:
    given = document(folder / "data.ttl", data)
    other = given if shapes is None else document(folder / "shapes.ttl", shapes)
    return ask(folder, answer, "validation", data=given, shapes=other,
               **{"disallowed_severities": None, **fields})


@pytest.mark.parametrize(("profile", "number"), [
    ("shacl12-core", 3), ("shacl12-inference-rules", 2), ("shacl12-node-expr", 2),
])
def test_the_example_suite(folder: Folder, profile: str, number: int) -> None:
    folder.settings(RESULTS.format(profile=profile))
    result = folder.pytest("-rA")
    result.assert_outcomes(passed=number)
    # The judge could look at each blank node.
    result.stdout.no_fnmatch_line("*not checked*")


def test_only_the_methods_of_the_product_are_tasks() -> None:
    class Rules(ShaclWorker):
        product = "rules"
        version = "1"

        def infer(self, data: Graph, rules: Graph, question: Any) -> Graph:
            return data

    channel = Lines()
    Rules().serve(channel)
    assert channel.sent[0]["tasks"] == ["derivation"]


def test_the_input_comes_back_with_the_same_blank_nodes(tmp_path: Path) -> None:
    def report(data: Graph, shapes: Graph, _: object) -> Graph:
        found = Graph()
        found.add((next(data.subjects(A)), A, next(shapes.subjects(A))))
        return found

    # Both documents have a blank node with the same label. They are two nodes.
    _, reply, written = validate(
        tmp_path, report, '_:x <a:a> "01"^^<http://www.w3.org/2001/XMLSchema#integer> .',
        '_:x <a:a> "\\"\\\\\\n\\r\\t\\u0007"@en-GB, <#here> .',
    )
    assert reply == {"id": 7, "answer": "report"}
    (first, _, second), = written.graph(rdflib.graph.DATASET_DEFAULT_GRAPH_ID)
    assert first != second
    (node, _, value), = written.graph(DATA)
    assert (node, str(value)) == (first, "01")
    assert set(written.graph(SHAPES)) == {
        (second, A, Literal('"\\\n\r\t\x07', lang="en-GB")),
        (second, A, URIRef("http://example.org/#here")),
    }


def test_one_document_is_one_graph(tmp_path: Path) -> None:
    worker, _, written = validate(tmp_path, lambda data, *_: data, "_:x <a:a> _:x .", None)
    assert worker.given[0] is worker.given[1]
    (node, _, _), = written.graph(rdflib.graph.DATASET_DEFAULT_GRAPH_ID)
    assert list(written.graph(DATA)) == [(node, A, node)]
    assert not list(written.graph(SHAPES))


def test_imports_go_to_the_product_and_not_back(tmp_path: Path) -> None:
    more = document(tmp_path / "more.ttl", "@prefix my: <a:other> . <a:more> <a:a> 2 .")
    shapes = document(tmp_path / "shapes.ttl", "@prefix my: <a:my> . [] <a:a> 1 .")
    worker, _, written = validate(
        tmp_path, Graph(), "<a:data> <a:a> 0 .", "@prefix my: <a:my> . [] <a:a> 1 .",
        # An import can lead back to the shapes.
        imports=[{"iri": "a:m", "document": more}, {"iri": "a:s", "document": shapes}],
    )
    data, together, question = worker.given
    assert (len(data), len(together)) == (1, 2)
    # Some products use the prefixes of the shapes in SPARQL.
    assert dict(together.namespaces())["my"] == URIRef("a:my")
    assert isinstance(question, ValidationQuestion)
    assert len(written.graph(SHAPES)) == 1


@pytest.mark.parametrize(("answer", "expected"), [
    (True, {"answer": "conforms"}),
    (False, {"answer": "does-not-conform"}),
    (BadShapes("no path"), {"answer": "failure", "reason": "BadShapes: no path"}),
    (lambda *_: BadShapes("no path"), {"answer": "failure", "reason": "BadShapes: no path"}),
    # Nobody said that these mean failure.
    (ValueError("oh"), {"answer": "error", "error": "internal", "reason": "ValueError: oh"}),
    (lambda *_: ValueError("oh"),
     {"answer": "error", "error": "internal", "reason": "ValueError: oh"}),
    (Unsupported("later"), {"answer": "unsupported", "reason": "later"}),
])
def test_each_result_has_its_answer(tmp_path: Path, answer: Any, expected: dict[str, Any]) -> None:
    _, reply, _ = validate(tmp_path, answer, "", "")
    assert reply == {"id": 7} | expected


@pytest.mark.parametrize("answer", [
    Unsupported("later"), ProductError(ErrorKind.LIMIT, "too much"),
])
def test_only_the_product_can_fail(
    tmp_path: Path, answer: Exception, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(Fixed, "failures", (Exception,))
    _, reply, _ = validate(tmp_path, answer, "", "")
    assert reply["answer"] in ("unsupported", "error")
    assert reply["reason"] == str(answer)


def test_a_blank_node_with_any_name_can_be_written(tmp_path: Path) -> None:
    def report(data: Graph, *_: object) -> Graph:
        found = Graph()
        found.add((BNode("no label: ."), A, BNode("")))
        return found

    _, reply, written = validate(tmp_path, report, "", "")
    assert reply == {"id": 7, "answer": "report"}
    (first, _, second), = written.graph(rdflib.graph.DATASET_DEFAULT_GRAPH_ID)
    assert first != second


def test_terms_of_rdf_1_2(tmp_path: Path) -> None:
    class Directed(Literal):
        direction = "rtl"

    class TripleTerm(rdflib.term.Identifier):
        subject, predicate, object = BNode("x"), A, Directed("a", lang="ar")

        def n3(self, namespace_manager: Any = None) -> str:
            raise NotImplementedError

    def report(*_: object) -> Graph:
        found = Graph()
        found.add((BNode("x"), A, TripleTerm("t")))
        return found

    # RDFLib can't read these, so the test looks at the text.
    given = document(tmp_path / "data.ttl", "")
    fields = {"data": given, "shapes": given, "disallowed_severities": None}
    Fixed(report).serve(Lines(request("validation", tmp_path / "facts", **fields)))
    assert (tmp_path / "facts").read_text("utf-8") == \
        '_:b0 <a:a> <<( _:b0 <a:a> "a"@ar--rtl )>> .\n'


def test_a_document_that_rdflib_refuses(tmp_path: Path) -> None:
    _, reply, _ = validate(tmp_path, True, "", "<a:a> <a:b> ")
    assert (reply["answer"], reply["error"]) == ("error", "syntax")
    assert rdflib.NORMALIZE_LITERALS


def test_only_new_facts_come_back(tmp_path: Path) -> None:
    def infer(data: Graph, rules: Graph, _: object) -> Graph:
        node = next(data.subjects(A))
        data.add((node, A, Literal("new")))
        return data

    _, reply, written = ask(
        tmp_path, infer, "derivation", data=document(tmp_path / "data.ttl", '_:x <a:a> "old" .'),
        rules=document(tmp_path / "rules.ttl", '<a:r> <a:a> "rule" .'),
    )
    assert reply == {"id": 7, "answer": "facts", "contradiction": False}
    (node, _, value), = written.graph(rdflib.graph.DATASET_DEFAULT_GRAPH_ID)
    assert str(value) == "new"
    assert [(s, str(o)) for s, _, o in written.graph(DATA)] == [(node, "old")]


def test_nodes_keep_their_order(tmp_path: Path) -> None:
    given = document(tmp_path / "data.ttl", '<a:t> <a:e> [ <a:f> _:x ] ; <a:n> 7 .')
    pointer = {"start": "a:t", "path": ["a:e"]}
    fields: dict[str, Any] = {
        "data": given, "expression": pointer, "focus": {"start": "a:t", "path": ["a:e", "a:f"]},
        "scope": [{"name": "n", "value": {"start": "a:t", "path": ["a:n"]}}],
    }
    worker, reply, written = ask(
        tmp_path, lambda _, expression, focus, *__: [focus, A, focus], "evaluation", **fields
    )
    assert reply == {"id": 7, "answer": "nodes"}
    _, expression, focus, scope, question = worker.given
    assert isinstance(expression, BNode)
    assert scope == {"n": Literal(7)}
    assert isinstance(question, EvaluationQuestion)
    found = {str(p).rsplit("_")[-1]: o
             for _, p, o in written.graph(rdflib.graph.DATASET_DEFAULT_GRAPH_ID)}
    node = next(written.graph(DATA).objects(None, URIRef("a:f")))
    assert found == {"1": node, "2": A, "3": node}
    assert isinstance(focus, BNode)
    fields["expression"] = {"start": "a:t", "path": ["a:z"]}
    _, reply, _ = ask(tmp_path, [], "evaluation", **fields)
    assert reply["reason"] == "LookupError: a:t has 0 values of a:z, not 1"
    assert json.dumps(reply)
