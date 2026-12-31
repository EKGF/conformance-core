---
title: Test a Python product
nav_order: 3
permalink: /python/
description: Test a product in Python with one class, and see each question of a conformance suite as a test in pytest.
---

# Test a Python product

This package tests a product in Python with the conformance suites for graph standards, such as RDF, OWL, SHACL and
SPARQL. A suite has small documents with questions. You write one class that passes the questions on to your product.
The package asks, judges the answers, and shows each question as a test in pytest.

- **One judge.** The command `conformance`, written in Rust, judges every answer. Products in Rust get the same judge.
- **Your product runs as a process of its own.** A crash or an endless loop is one failed check, and the run goes on.
- **No other packages.** It needs only Python 3.11 or newer. The plug-in needs pytest, and the classes for SHACL and SPARQL need the
  RDFLib that your product brings.

## Install it

```sh
pip install "conformance-core[pytest]"
```

This also installs the command `conformance`. Without pytest, leave out `[pytest]`.

## Write the class

```python
# my_worker.py
from conformance_core import Facts, MediaType, PremiseQuestion, Worker


class MyEngine(Worker):
    product = "my-engine"
    media_types = (MediaType("application/n-triples"),)

    def __init__(self) -> None:
        import my_engine

        self.engine = my_engine
        self.version = my_engine.__version__

    def closure(self, question: PremiseQuestion) -> Facts:
        result = self.engine.run([document.path for document in question.sources])
        return Facts(result.lines_of_n_triples(), contradiction=result.has_contradiction)

    consistency = entailment = closure


if __name__ == "__main__":
    MyEngine.main()
```

There is one method for each task. A task without a method counts as *unsupported*, which is no failure.

| Method | The question | Answers |
| --- | --- | --- |
| `consistency` | Do the facts contradict each other? | `Answer.CONSISTENT`, `INCONSISTENT`, `NONE_FOUND`, `Facts` |
| `entailment` | Does the goal follow? | `Answer.PROVED`, `REFUTED`, `NOT_DERIVED`, `Facts` |
| `closure` | What follows? | `Facts` |
| `reading` | Is the document right? | `Answer.ACCEPTED`, `REFUSED`, `Facts` |
| `writing` | What does the document say after it was written in another format? | `Facts` |
| `sameness` | Do both documents say the same? | `Answer.SAME`, `Different` |
| `membership` | Is each document in the profile? | `Answer.MEMBER`, `NOT_MEMBER` |
| `validation` | Does the data conform to the shapes? | `Report`, `Failure`, `Answer.CONFORMS`, `DOES_NOT_CONFORM` |
| `derivation` | Which new facts do the rules give? | `Facts`, `Failure` |
| `evaluation` | Which nodes does the expression give? | `Nodes`, `Failure` |
| `querying` | What does the query give? | `Solutions`, `True`, `False`, `Facts`, `Failure` |
| `updating` | What is in the dataset after the update? | `Facts`, `Failure` |
| `result_writing` | What does the query give, written in a format? | `Written`, `Failure` |

If your product works with graphs of RDFLib, there are classes that do more of the work, for [SHACL](#validate-with-graphs-of-rdflib) and for
[SPARQL](#query-and-update-datasets-of-rdflib).

- `Facts` has everything that is given and derived, as lines of N-Triples or N-Quads. The judge finds the answer in them. It
  can look for a goal only if the suite has the goal in N-Triples or N-Quads. Otherwise read `question.goal` yourself.
- `Solutions` has the names of the columns, and for each row the terms as N-Triples writes them:
  `Solutions(["x", "y"], [{"x": "<http://example.org/a>", "y": '"1"'}, {"x": "_:b"}])`. Leave out what has no value. The package writes the rest.
- `Facts` for `updating` has the whole dataset after the update, as N-Quads. For a query it has the graph of `CONSTRUCT`.
- `Written` has the bytes of the result, exactly as the product writes them.
- Say honestly whether something is proven. `NOT_DERIVED` and `NONE_FOUND` mean that the product found nothing.
- Raise `Unsupported("why")` for a question that your product does not claim to answer.
- Raise `ProductError(ErrorKind.SYNTAX, "why")` when the product refuses a document that should be right. Any other
  exception counts as an internal error, with its type and message.
- `question.recognized_datatypes` says which datatypes count, or is `None` if the semantics fixes them. Give them to your
  product. If it can't choose its datatypes, raise `Unsupported` when the answer could depend on that:
  [the table](https://ekgf.org/conformance-core/process-protocol/#recognized-datatypes) says when.
- Import the product in the constructor, not at the top of the file. Then nothing that it prints at the start disturbs
  the questions. After that, your product can print what it likes: it goes to stderr.
- The question never tells the name of the case, and never points to the right answer.
- If your product starts other processes, let it end them too. After a crash or a time limit the runner stops them on Linux
  and macOS, but on Windows it stops only the worker.

## Validate with graphs of RDFLib

If your SHACL product works with graphs of RDFLib, take `ShaclWorker`. It reads the documents, and gives the result back with
the input, so that the judge can see whether the blank nodes are the right ones.

```python
# my_worker.py
from conformance_core.shacl import ShaclWorker


class MyShacl(ShaclWorker):
    product = "my-shacl"

    def __init__(self) -> None:
        import my_shacl

        self.shacl = my_shacl
        self.version = my_shacl.__version__
        self.failures = (my_shacl.ShapeLoadError,)

    def validate(self, data, shapes, question):
        conforms, report, text = self.shacl.validate(data, shacl_graph=shapes)
        return report


if __name__ == "__main__":
    MyShacl.main()
```

| Method | Gives |
| --- | --- |
| `validate(data, shapes, question)` | The report as a graph. A product without reports gives `True` or `False` |
| `infer(data, rules, question)` | A graph with the new facts. The given ones may be in it: they are taken out |
| `evaluate(data, expression, focus, scope, question)` | The nodes in their order. `scope` has the variables with their values |

- Write only the methods that your product has.
- `failures` has the exceptions that mean *these shapes, rules or this expression can't be used*. Some tests ask for exactly
  that. Take the narrowest ones: any other exception is an error of the product, also when a failure is right. An exception that
  `validate` returns counts as one that it raises.
- Change the graphs as you like. The input that goes back is a copy from before. But if the data and the rules are one graph, what your
  product writes into the rules counts as a new fact. Give it a copy of the rules then.
- `question.disallowed_severities` is not `None` if other severities than usual make the data not conform. Raise `Unsupported` if
  your product can't do that.
- `shapes` and `rules` have the imports in them, and `question.missing_imports` names what the suite does not have.
- RDFLib reads the documents. For another reader, or for formats that RDFLib does not know, write your own method `read` and list
  the formats in `media_types`.

## Query and update datasets of RDFLib

If your SPARQL product works with datasets of RDFLib, take `SparqlWorker`. It reads the documents, and gives back the rows, the graph or the
whole dataset. Rows keep their order, and a row without any value is not lost.

```python
# my_worker.py
from conformance_core.sparql import SparqlWorker


class MySparql(SparqlWorker):
    product = "my-sparql"

    def __init__(self) -> None:
        import my_sparql

        self.sparql = my_sparql
        self.version = my_sparql.__version__
        self.failures = (my_sparql.SparqlError,)

    def query(self, dataset, text, question):
        return self.sparql.query(dataset, text, base=question.query.base)

    def update(self, dataset, text, question):
        self.sparql.update(dataset, text)


if __name__ == "__main__":
    MySparql.main()
```

| Method | Gives |
| --- | --- |
| `query(dataset, text, question)` | A `Result` of RDFLib. It is also used for the questions about written results |
| `update(dataset, text, question)` | Nothing. It changes the dataset |
| `connect(endpoints)` | Nothing. It lets `SERVICE` ask these datasets. Without this method, questions with endpoints are not supported |

- `failures` has the exceptions that mean *this query or update fails*. Some tests ask for exactly that. Any other exception is an error of the
  product, also when a failure is right.
- **Your product must not use the network.** `FROM <x>` means the graph `x` of the dataset. For a product that uses the SPARQL of RDFLib, set
  `rdflib.plugins.sparql.SPARQL_LOAD_GRAPHS = False` in the constructor. An endpoint that `connect` did not get does not answer.
- `question.requires` names features that a product may leave out. Raise `Unsupported` if yours has not all of them.
- If a part of the suite needs an extension of RDF that RDFLib can't read, write your own method `read`, and raise `Unsupported` there.

## Run it with pytest

Put a file `conformance.toml` among your tests:

```toml
[[run]]
name = "owl2-rl"
suite = "suites/w3c-owl2"
profile = "owl2-rl"
semantics = "owl2-rdf-based-semantics"
worker = "my_worker.py"
known_failures = "known-failures.toml"
```

pytest finds this file by itself. Each check is a test, such as `conformance.toml::owl2-rl::some-case/entails`. All
usual options work, also `-k` and `pytest-xdist`.

| Field | Meaning |
| --- | --- |
| `name` | The name of the run, in the names of the tests. |
| `suite` | The folder of the suite. Paths start at the folder of this file. |
| `profile`, `semantics` | Which checks. `semantics` is optional. |
| `kinds` | Optional: only these kinds of checks, such as `["entails"]`. |
| `worker` | The file with your class. It runs with the Python that runs pytest. |
| `command` | Instead of `worker`: a whole command, such as `["../other-env/bin/python", "my_worker.py"]`. |
| `known_failures` | Optional: the [list of checks that fail for now](https://ekgf.org/conformance-core/known-failures/). |
| `expected_results` | Optional: the [number of checks for each result](https://ekgf.org/conformance-core/known-failures/#all-results-as-numbers). |
| `time_limit`, `start_limit` | Optional: seconds for a check and for the start. 30 by default. |

| Result | In pytest |
| --- | --- |
| passed; passed, nothing found | passed |
| failed | failed, with the words of the judge |
| known failure | xfailed. It is strict: when the check passes, or fails in another way, the test fails |
| unsupported, erratum | skipped, with the reason |

At the end there is a table with a row for each kind of check. Look at the column *nothing found*: a product that does
nothing passes those checks too.

With `expected_results` a check fails when its result is not in that file, also when it is "unsupported". When all checks of the
run have a result, the numbers must be right too. If not, the end of the output says so, and pytest fails, although each test passed. If you choose only
some checks, as with `-k`, it says that it did not compare the numbers. That is no failure.

## Look for a mistake with a debugger

Your product normally runs in another process, where a debugger can't follow. With this option it runs inside pytest:

```sh
pytest "conformance.toml::owl2-rl::some-case/entails" --conformance-in-process --pdb
```

`breakpoint()` in your class works then too. The judge stays the same. It takes one check at a time, there is no time limit,
and a crash of the product ends pytest.

## Run it without pytest

```sh
conformance run --suite suites/w3c-owl2 --profile owl2-rl --reports reports -- python my_worker.py
```

This shows each check and the table, and writes a report in [EARL](https://www.w3.org/TR/EARL10-Schema/), the vocabulary of
the W3C for test results. The exit code is 0 when all is well, 101 when a check failed, and 2 when the command could not do
its work. `conformance list` shows the checks without running them.
`--known-failures` and `--expected-results` take the same files as above.

A product in another language can use the same command:
[the protocol](https://ekgf.org/conformance-core/process-protocol/) is small.

## Compare two versions of a product

Give each version an environment of its own, and use the same class. Make two runs with `command`, one for each
environment. If both versions say the same about themselves, let the constructor check which one it has, and stop if it
is the wrong one. Otherwise you may compare a version with itself.
