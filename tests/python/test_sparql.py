"""The base class for a SPARQL product that works with datasets of RDFLib."""
from __future__ import annotations

from pathlib import Path
from typing import Any

import pytest
import rdflib
from conftest import Folder
from rdflib import BNode, Dataset, Graph, Literal, URIRef, Variable
from rdflib.graph import DATASET_DEFAULT_GRAPH_ID
from rdflib.query import Result
from test_shacl import document
from test_worker import Lines, request

from conformance_core import ErrorKind, ProductError, Solutions, Unsupported
from conformance_core.sparql import SparqlWorker

A, B = URIRef("a:a"), URIRef("a:b")
RS = "http://www.w3.org/2001/sw/DataAccess/tests/result-set#"
RUNS = "".join(f"""
[[run]]
name = "{profile}"
suite = "suite"
profile = "{profile}"
worker = "example_sparql.py"
""" for profile in ("sparql11-query", "sparql11-update"))


class Refused(Exception):
    """What means failure."""


class Fixed(SparqlWorker):
    """Gives, or raises, what the test wants."""

    product = "fixed"
    version = "1"
    failures: tuple[type[Exception], ...] = (Refused,)

    def __init__(self, answer: Any) -> None:
        self.answer = answer
        self.given: list[Any] = []

    def query(self, *given: Any) -> Any:
        self.given = list(given)
        if isinstance(self.answer, Exception):
            raise self.answer
        return self.answer(*given) if callable(self.answer) else self.answer

    update = query  # type: ignore[assignment]


class WithServices(Fixed):
    """Knows endpoints."""

    def connect(self, endpoints: Any) -> None:
        self.endpoints = endpoints


def ask(
    folder: Path, answer: Any, task: str = "querying", worker: type[Fixed] = Fixed, **fields: Any
) -> tuple[Any, dict[str, Any], Path]:
    """The worker, its answer, and the file that it wrote."""
    statement = document(folder / "statement", "a\r\nstatement \u00e9", "http://example.org/q")
    given = {"dataset": [], "services": [], "requires": [],
             "update" if task == "updating" else "query": statement}
    product, channel = worker(answer), Lines(request(task, folder / "facts", **given | fields))
    product.serve(channel)
    return product, channel.sent[1], folder / "facts"


def select(columns: list[str], *rows: dict[str, Any]) -> Result:
    result = Result("SELECT")
    result.vars = list(map(Variable, columns))
    result.bindings = [{Variable(name): value for name, value in row.items()} for row in rows]
    return result


def test_the_example_suite(folder: Folder) -> None:
    folder.settings(RUNS)
    folder.pytest("-rA").assert_outcomes(passed=8)


def test_only_the_methods_of_the_product_are_tasks() -> None:
    class Updates(SparqlWorker):
        product = "updates"
        version = "1"

        def update(self, dataset: Dataset, text: str, question: Any) -> None:
            raise NotImplementedError

    channel = Lines()
    Updates().serve(channel)
    assert channel.sent[0]["tasks"] == ["updating"]
    channel = Lines()
    Fixed(None).serve(channel)
    assert channel.sent[0]["tasks"] == ["querying", "updating", "result-writing"]


def test_the_dataset_and_the_text_as_they_are(tmp_path: Path) -> None:
    whole = document(tmp_path / "w.trig", "<a:a> <a:a> 1 . <a:g> { <a:a> <a:a> 2 }")
    parts = [
        {"graph": None, "document": document(tmp_path / "1.ttl", '_:x <a:a> "01"^^<a:t> .')},
        {"graph": "a:g", "document": document(tmp_path / "2.ttl", "_:x <a:a> <#here> .")},
        {"graph": None, "document": whole | {"media_type": "application/trig"}},
    ]
    worker, _, _ = ask(tmp_path, select([]), dataset=parts)
    dataset, text, question = worker.given
    assert text == "a\r\nstatement \u00e9"
    assert question.query.base == "http://example.org/q"
    default, named = dataset.graph(DATASET_DEFAULT_GRAPH_ID), dataset.graph(URIRef("a:g"))
    assert (len(default), len(named)) == (2, 2)
    assert (None, A, URIRef("http://example.org/#here")) in named
    first, second = (next(s for s, _, _ in g if isinstance(s, BNode)) for g in (default, named))
    assert first != second


def test_rows_keep_their_order_and_their_empty_places(tmp_path: Path) -> None:
    node = BNode("no label: .")
    found = select(["x", "\U0001f600y"], {"x": node, "\U0001f600y": Literal('"')}, {}, {"x": node})
    _, reply, file = ask(tmp_path, found)
    assert reply == {"id": 7, "answer": "solutions"}
    lines = file.read_text("utf-8").splitlines()
    assert lines[1:3] == [f'_:conformance-table <{RS}resultVariable> "x" .',
                          f'_:conformance-table <{RS}resultVariable> "\U0001f600y" .']
    graph = Graph().parse(file, format="nt")
    index, binding, value = (URIRef(RS + name) for name in ("index", "binding", "value"))
    rows = [next(graph.subjects(index, Literal(number))) for number in (1, 2, 3)]
    values = [{v for cell in graph.objects(row, binding) for v in graph.objects(cell, value)}
              for row in rows]
    assert [len(v) for v in values] == [2, 0, 1]
    assert values[2] < values[0]
    assert Literal('"') in values[0]


@pytest.mark.parametrize("value", [True, False])
def test_yes_or_no(tmp_path: Path, value: bool) -> None:
    result = Result("ASK")
    result.askAnswer = value
    _, reply, file = ask(tmp_path, result)
    assert reply == {"id": 7, "answer": "boolean", "value": value}
    assert not file.exists()


def test_a_graph(tmp_path: Path) -> None:
    result = Result("CONSTRUCT")
    result.graph = Graph()
    result.graph.add((BNode("n"), A, Literal("a", lang="en")))
    _, reply, file = ask(tmp_path, result)
    assert reply == {"id": 7, "answer": "facts", "contradiction": False}
    assert file.read_text("utf-8") == '_:b0 <a:a> "a"@en .\n'


def test_an_update_gives_the_whole_dataset(tmp_path: Path) -> None:
    def update(dataset: Any, *_: object) -> None:
        node = next(dataset.graph(DATASET_DEFAULT_GRAPH_ID).subjects())
        dataset.graph(B).add((node, A, B))
        dataset.graph(node).add((A, A, A))

    given = {"graph": None, "document": document(tmp_path / "1.ttl", "_:x <a:a> <a:a> .")}
    _, reply, file = ask(tmp_path, update, "updating", dataset=[given])
    assert reply == {"id": 7, "answer": "facts", "contradiction": False}
    assert set(file.read_text("utf-8").splitlines()) == {
        "_:b0 <a:a> <a:a> .", "_:b0 <a:a> <a:b> <a:b> .", "<a:a> <a:a> <a:a> _:b0 .",
    }


@pytest.mark.parametrize("task", ["querying", "updating", "result-writing"])
@pytest.mark.parametrize(("answer", "expected"), [
    (Refused("no"), {"answer": "failure", "reason": "Refused: no"}),
    # Nobody said that this means failure.
    (ValueError("oh"), {"answer": "error", "error": "internal", "reason": "ValueError: oh"}),
    (Unsupported("later"), {"answer": "unsupported", "reason": "later"}),
])
def test_exceptions(tmp_path: Path, task: str, answer: Any, expected: dict[str, Any]) -> None:
    _, reply, _ = ask(tmp_path, answer, task, write_as="text/csv")
    assert reply == {"id": 7} | expected


@pytest.mark.parametrize("answer", [
    Unsupported("later"), ProductError(ErrorKind.LIMIT, "too much"),
])
def test_only_the_product_can_fail(tmp_path: Path, answer: Exception) -> None:
    class All(Fixed):
        failures = (Exception,)

    _, reply, _ = ask(tmp_path, answer, worker=All)
    assert reply["answer"] in ("unsupported", "error")
    assert reply["reason"] == str(answer)


def test_an_error_at_a_later_row_is_a_failure_too(tmp_path: Path) -> None:
    def rows() -> Any:
        yield {Variable("x"): A}
        raise Refused("at the second row")

    result = select(["x"])
    result.bindings = rows()
    _, reply, file = ask(tmp_path, result)
    assert reply == {"id": 7, "answer": "failure", "reason": "Refused: at the second row"}
    assert not file.exists()


def test_written_results(tmp_path: Path) -> None:
    found = select(["x"], {"x": Literal("\u00e9")})
    _, reply, file = ask(tmp_path, found, "result-writing", write_as="text/csv")
    assert reply == {"id": 7, "answer": "result"}
    assert file.read_bytes() == "x\r\n\u00e9\r\n".encode()
    _, reply, _ = ask(tmp_path, found, "result-writing", write_as="a/b")
    assert reply == {"id": 7, "answer": "unsupported", "reason": "no name for a/b"}

    class Unknown(Fixed):
        result_formats = {"a/b": "nobody-writes-this"}  # noqa: RUF012

    _, reply, _ = ask(tmp_path, found, "result-writing", Unknown, write_as="a/b")
    assert reply["answer"] == "unsupported"


def test_endpoints(tmp_path: Path) -> None:
    data = {"graph": None, "document": document(tmp_path / "1.ttl", "<a:a> <a:a> <a:a> .")}
    services = [{"endpoint": "a:s", "dataset": [data]}]
    worker, reply, _ = ask(tmp_path, select([]), services=services)
    assert reply["answer"] == "unsupported"
    assert worker.given == []
    worker, reply, _ = ask(tmp_path, select([]), worker=WithServices, services=services)
    assert reply["answer"] == "solutions"
    assert (A, A, A) in worker.endpoints["a:s"].graph(DATASET_DEFAULT_GRAPH_ID)


def test_data_that_rdflib_refuses(tmp_path: Path) -> None:
    given = {"graph": None, "document": document(tmp_path / "1.ttl", "<a:a> <a:b> ")}
    _, reply, _ = ask(tmp_path, select([]), dataset=[given])
    assert (reply["answer"], reply["error"]) == ("error", "syntax")
    assert rdflib.NORMALIZE_LITERALS


def test_a_column_that_is_there_twice_is_an_error() -> None:
    solutions = Solutions(["x", "y", "x"], [])
    with pytest.raises(ValueError, match="'x' is there twice"):
        list(solutions.statements)
