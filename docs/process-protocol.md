---
title: The protocol for processes
nav_order: 4
permalink: /process-protocol/
description: How a product in Python or any other language takes part, as a process that answers questions line by line.
---

# The protocol for products in other languages

A product that is not written in Rust can take part as a process, the *worker*. The runner starts it, asks questions,
and judges the answers. The worker never judges. A question never names the case, and never points to the
expected result. In some suites a document that the worker has to read also holds that result: a worker must not look for it.

This is version 1 of the protocol. A complete small worker is in `tests/worker/example_worker.py`.
In Python you don't need to know this protocol: the [Python package](python.md) has a base class that speaks it.

## The channel

- The runner writes questions to the **stdin** of the worker, and the worker writes answers to its **stdout**.
- Each message is one JSON object on one line, in UTF-8, and ends with a newline.
- A line from the worker has at most 1 MiB. Facts go into a file, so lines stay short.
- Nothing else may come on stdout. Many products print things. So the first thing that a worker does is to keep stdout for
  itself and to send all other output to **stderr**. In Python:

  ```python
  channel = os.fdopen(os.dup(1), "w", encoding="utf-8", newline="\n")
  os.dup2(2, 1)
  ```

- The runner reads stderr all the time. It shows the end of it when the worker crashes.
- Write out each line at once (*flush*). Otherwise both sides wait for each other.

## The first line

The worker starts by saying what it is, before any question:

```json
{"protocol": 1, "product": "example", "version": "1.0.0", "tasks": ["consistency", "entailment"], "semantics": ["owl2-rdf-based-semantics"], "media_types": ["application/n-triples", "text/turtle"]}
```

| Field | Meaning |
| --- | --- |
| `protocol` | The number 1. The runner refuses any other number. |
| `product`, `version` | The name and version for the reports. |
| `iri` | Optional: the address of the product. |
| `tasks` | What it can do; see the next table. Other checks count as not supported. |
| `semantics` | The meanings that it can reason with, by profile name. An empty list means: ask me each time. |
| `media_types` | The formats that it reads. If a document exists in several formats, the runner picks one of these. |

Unknown fields are an error, here and in answers. The first line must be the same each time that the worker starts.

## Questions

```json
{"id": 7, "task": "entailment", "profile": "owl2-rl", "semantics": "owl2-rdf-based-semantics", "recognized_datatypes": null, "premise": {"path": "/tmp/x/document-1.nt", "media_type": "application/n-triples", "base": null, "declared_encoding": null}, "goal": null, "documents": [], "write_as": null, "member_of": null, "imports": [], "facts": "/tmp/x/facts-7.nq"}
```

Every field is always there. A field that has no meaning for the task is `null` or an empty list. There are two exceptions, so that an older
worker never sees a field that it doesn't know: `missing_imports`, the own fields of [three tasks](#reports-new-facts-and-nodes), and those of
the tasks with a [query or an update](#queries-and-updates).

| Task | The question | Fields | Answers |
| --- | --- | --- | --- |
| `consistency` | Do the facts contradict each other? | `premise` | `consistent`, `inconsistent`, `none-found`, `facts` |
| `entailment` | Does the goal follow? | `premise`, `goal` | `proved`, `refuted`, `not-derived`, `facts` |
| `closure` | What follows? | `premise` | `facts` |
| `reading` | Read the document. | one of `documents` | `accepted`, `refused`, `facts` |
| `writing` | Read the document, write it in another format, and read that again. | one of `documents`, `write_as` | `facts` |
| `sameness` | Do both documents say the same? | two `documents` | `same`, `different` |
| `membership` | Is each document in the profile? | `documents`, `member_of` | `member`, `not-member` |
| `validation` | Does the data conform to the shapes? | `data`, `shapes`, `disallowed_severities` | `report`, `failure`, `conforms`, `does-not-conform` |
| `derivation` | Which new facts do the rules give? | `data`, `rules` | `facts`, `failure` |
| `evaluation` | Which nodes does the expression give? | `data`, `expression`, `focus`, `scope` | `nodes`, `failure` |
| `querying` | What does the query give? | `query`, `dataset`, `services`, `requires` | `solutions`, `boolean`, `facts`, `failure` |
| `updating` | What is in the dataset after the update? | `update`, `dataset`, `services`, `requires` | `facts`, `failure` |
| `result-writing` | What does the query give, written in a format? | as `querying`, and `write_as` | `result`, `failure` |

Each task can also have the answers `unsupported` and `error`.

- `profile` and `semantics` say under which rules the question is asked. `semantics` is `null` if the meaning doesn't matter.
- `recognized_datatypes` is a list of IRIs or `null`; see [Recognized datatypes](#recognized-datatypes).
- `goal` can be `null`: then the product does not read any format that the goal has. The answer must then be `facts` or
  `unsupported`, and the runner looks for the goal.
- `path` is a file on this computer. Its name says nothing about the case. Do not change it.
- `base` is the address for relative names in the document. `declared_encoding` is the encoding that the document
  names itself; the file is always in UTF-8.
- `imports` are the documents that are imported, each with its `iri` and `document`. Do not load anything from the web. If an import
  statement names something that is not in `imports`, the document exists, but the suite doesn't have it: go on without it.
  `missing_imports` is the list of these IRIs. The field is only there when there is one, so that you can say it in a `reason`. If there is a premise,
  it reaches all of them, directly or through another import. So read the premise and each document in `imports`, and you have everything: you need
  not follow the import statements. An import can lead back to the premise. Then it has the same `path` and `base`, and you read it only once.
  Blank nodes of two documents are never the same. For `membership`, look at the import statements of each document yourself.

### Reports, new facts and nodes

These three tasks have fields of their own, which no other task has:

```json
{"id": 8, "task": "validation", "profile": "shacl12-core", "semantics": null, "recognized_datatypes": null, "premise": null, "goal": null, "documents": [], "write_as": null, "member_of": null, "imports": [], "facts": "/tmp/x/facts-8.nq", "data": {"path": "/tmp/x/document-2.ttl", "media_type": "text/turtle", "base": "http://example.org/data", "declared_encoding": null}, "shapes": {"path": "/tmp/x/document-3.ttl", "media_type": "text/turtle", "base": "http://example.org/shapes", "declared_encoding": null}, "disallowed_severities": null}
{"id": 9, "task": "derivation", "profile": "shacl12-inference-rules", "semantics": null, "recognized_datatypes": null, "premise": null, "goal": null, "documents": [], "write_as": null, "member_of": null, "imports": [], "facts": "/tmp/x/facts-9.nq", "data": {"path": "/tmp/x/document-2.ttl", "media_type": "text/turtle", "base": "http://example.org/data", "declared_encoding": null}, "rules": {"path": "/tmp/x/document-4.ttl", "media_type": "text/turtle", "base": "http://example.org/rules", "declared_encoding": null}}
{"id": 10, "task": "evaluation", "profile": "shacl12-node-expr", "semantics": null, "recognized_datatypes": null, "premise": null, "goal": null, "documents": [], "write_as": null, "member_of": null, "imports": [], "facts": "/tmp/x/facts-10.nq", "data": {"path": "/tmp/x/document-5.ttl", "media_type": "text/turtle", "base": "http://example.org/test", "declared_encoding": null}, "expression": {"start": "http://example.org/test", "path": ["http://example.org/expression"]}, "focus": {"start": "http://example.org/test", "path": ["http://example.org/focus"]}, "scope": [{"name": "number", "value": {"start": "http://example.org/test", "path": ["http://example.org/number"]}}]}
```

- `data`, `shapes` and `rules` are documents. If two of them have the same `path` and `base`, it is one document. Read it once, so that its blank
  nodes stay the same.
- `imports` belong to the shapes or the rules, and for `evaluation` to the data. Don't follow import statements in the data of the other two tasks.
- `disallowed_severities` is a list of IRIs, or `null` for what the standard says. Results of these severities make the data not conform.
- `expression`, `focus` and each `value` in `scope` are nodes of the data. Because such a node often has no name, the question says how to reach it: go to
  `start`, and then follow the predicates of `path`. Each step has exactly one value. `focus` can be `null`.
- Keep the text of literals as it is: `"01"` stays `"01"`.

Write the result to the path in `facts`. A report and a list of nodes are in the default graph:

- for `report`: the validation report, as SHACL describes it,
- for `facts`: only the new facts, and none that was in the data already, each in its own graph. So a new fact of the default graph is in the default
  graph, and a new fact of a named graph has the name of that graph at the end. `contradiction` is false,
- for `nodes`: one blank node with the nodes as values of `rdf:_1`, `rdf:_2` and so on, in the order in which the expression gives them. No nodes is
  an empty file.

If the result can have a blank node of the input, also write the input to the same file: the data in the graph `urn:conformance:data`, and the
shapes or rules in the graph `urn:conformance:shapes`, if they are another document. A blank node has the same label in all graphs. Write only
what was in these documents, without imports. Data with named graphs can't be given back this way, because there is one graph for all data: then leave the input
out. If you leave the input out, the check can still pass, but the report says that nobody looked which blank nodes they are.
[How results are compared](reports.md) says what counts.

`failure` means that the product decided that the shapes, the rules or the expression can't be used. It is the right answer to some checks. Give it only for
the exceptions of the product that mean this. Any other exception is an `error`. `conforms` and `does-not-conform` are for a product that has no
report. A complete worker for the three tasks is in `tests/worker/result_worker.py`.

### Queries and updates

These tasks have fields of their own too:

```json
{"id": 11, "task": "querying", "profile": "sparql11-query", "semantics": null, "recognized_datatypes": null, "premise": null, "goal": null, "documents": [], "write_as": null, "member_of": null, "imports": [], "facts": "/tmp/x/facts-11.nq", "query": {"path": "/tmp/x/document-6.rq", "media_type": "application/sparql-query", "base": "http://example.org/query", "declared_encoding": null}, "dataset": [{"graph": null, "document": {"path": "/tmp/x/document-7.ttl", "media_type": "text/turtle", "base": "http://example.org/data", "declared_encoding": null}}], "services": [{"endpoint": "http://example.org/sparql", "dataset": [{"graph": null, "document": {"path": "/tmp/x/document-8.ttl", "media_type": "text/turtle", "base": "http://example.org/other", "declared_encoding": null}}]}], "requires": []}
{"id": 12, "task": "updating", "profile": "sparql11-update", "semantics": null, "recognized_datatypes": null, "premise": null, "goal": null, "documents": [], "write_as": null, "member_of": null, "imports": [], "facts": "/tmp/x/facts-12.nq", "update": {"path": "/tmp/x/document-9.ru", "media_type": "application/sparql-update", "base": "http://example.org/update", "declared_encoding": null}, "dataset": [{"graph": "http://example.org/g", "document": {"path": "/tmp/x/document-7.ttl", "media_type": "text/turtle", "base": "http://example.org/data", "declared_encoding": null}}], "services": [], "requires": []}
{"id": 13, "task": "result-writing", "profile": "sparql11-results-csv-tsv", "semantics": null, "recognized_datatypes": null, "premise": null, "goal": null, "documents": [], "write_as": "text/csv", "member_of": null, "imports": [], "facts": "/tmp/x/facts-13.nq", "query": {"path": "/tmp/x/document-6.rq", "media_type": "application/sparql-query", "base": "http://example.org/query", "declared_encoding": null}, "dataset": [], "services": [], "requires": []}
```

- Name `application/sparql-query` and `application/sparql-update` in `media_types`. Otherwise no check on them is asked.
- `dataset` is a list of documents. `graph` is the name of the graph that a document belongs to, or `null` for the default graph. A document in a format
  with named graphs is a whole dataset, and its `graph` is `null`. More documents for one graph are merged. Blank nodes of two documents are never the same.
- `FROM <x>` and `FROM NAMED <x>` in a query, and `USING <x>` in an update, mean the graph `x` of this dataset.
- `services` has the endpoints of `SERVICE`, each with the dataset that it asks. An endpoint that is not there doesn't answer. Never use the network,
  also not for `LOAD`.
- `requires` names features that a product may leave out, each by an address. Without one of them, the answer can be `unsupported`.
- The question doesn't say what the runner compares, such as the order of the rows.

The answers:

- `solutions`: the rows of `SELECT`. Write them to the path in `facts`, in the words of the W3C's tests; see below.
- `boolean`: yes or no, for `ASK`. The field `value` is true or false. There is no file.
- `facts` for `querying`: the graph of `CONSTRUCT`. For `updating`: **all** facts of the dataset after the update, also those that didn't change. A fact of a
  named graph has the name of the graph at the end. `contradiction` is false.
- `result`: the file in the format `write_as`, exactly as the product writes it. The path is the one in `facts`, although it ends with `.nq`.
- `failure`: the product decided that the query or the update fails, for instance because an endpoint doesn't answer.

Rows look like this. The words are in the namespace `http://www.w3.org/2001/sw/DataAccess/tests/result-set#`, here `rs:`.

```turtle
_:r a rs:ResultSet ; rs:resultVariable "x" , "y" ;
    rs:solution [ rs:index 1 ; rs:binding [ rs:variable "x" ; rs:value <http://example.org/a> ] , [ rs:variable "y" ; rs:value 2 ] ] ,
                [ rs:index 2 ; rs:binding [ rs:variable "x" ; rs:value _:b ] ] .
```

There is one `rs:resultVariable` for each column, also for one that never has a value. A name can't be there twice. Every row has its number as `rs:index`, from 1 on. A
variable without a value has no `rs:binding`. A blank node of the data has the same label in all rows. There is one
`rs:ResultSet`, and every fact in the file belongs to it, to one of its rows or to one binding. With any other fact the answer can't be judged. The file is in N-Triples, so write the short forms
of the example in full. A complete worker for these tasks, without any package, is in
`tests/worker/statement_worker.py`. In Python, [the package](python.md#query-and-update-datasets-of-rdflib) writes all this for you.

### Recognized datatypes

Under some semantics, what follows depends on the datatypes that have a meaning. If `xsd:integer` is recognized, `"01"` and `"1"` are the
same number. If not, nobody knows. Then `recognized_datatypes` is a list: exactly these are recognized, besides those that the semantics
always requires. An empty list means only the required ones. `null` means that the semantics has no such choice or fixes the set itself.

The best is to reason with exactly this set. A product with a fixed set may still answer when its set can't change the answer, because
with more datatypes more follows, and never less. Take both sets with the required datatypes: D is the set of the question, and F that of
the product.

| Answer | Safe if |
| --- | --- |
| `inconsistent`, `proved`, and `facts` | every datatype of F is in D |
| `consistent`, `refuted` | every datatype of D is in F |
| `none-found`, `not-derived` | always, because they claim nothing |
| `facts` for `closure` | F and D are the same |

Otherwise the answer is `unsupported`, with the datatypes in the reason.

## Answers

One line for each question, with the same `id`:

```json
{"id": 7, "answer": "facts", "contradiction": false}
```

| Answer | Meaning | Other fields |
| --- | --- | --- |
| `proved`, `refuted` | The goal follows. It is certain that it does not follow. | |
| `not-derived` | The product found no way to the goal. That proves nothing. | |
| `consistent`, `inconsistent` | It is proven. | |
| `none-found` | It found no contradiction. That proves nothing. | |
| `accepted`, `refused` | The document is right, or is wrong. | |
| `same`, `different` | | `reason` for `different` |
| `member`, `not-member` | Each document is in the profile, or at least one is not. | |
| `facts` | The facts are in the file; the runner finds the answer in them. | `contradiction`: true or false. It must be false for `derivation`, `querying` and `updating` |
| `report` | The report is in the file. | |
| `nodes` | The nodes are in the file. | |
| `solutions` | The rows are in the file. | |
| `boolean` | The query says yes or no. | `value`: true or false |
| `result` | The file has the result in the format that was asked for. | |
| `conforms`, `does-not-conform` | The data conforms to the shapes, or not. There is no report. | |
| `failure` | The product decided that the shapes, the rules or the expression can't be used, or that the query or the update fails. | `reason` |
| `unsupported` | The product can't do this one. | `reason` |
| `error` | It went wrong. | `error`: `syntax`, `limit` or `internal`; `reason` |

Say honestly whether an answer is proven. The reports count "passed, nothing found" apart.

A document that is wrong on purpose is `refused`. The error `syntax` is for a document that should be right.

### The file with facts

This is about all tasks except those with [a result of their own](#reports-new-facts-and-nodes) and those with a [query or an update](#queries-and-updates). Write the facts to the path in `facts`, as N-Quads or N-Triples in UTF-8, and close the file before you answer. For
reasoning, include the given facts and everything that follows. A literal may be the subject and a blank node the
predicate, because rules can produce such facts. For `writing`, these are the facts
that the product read back from what it wrote in the format `write_as`. The runner deletes the file.

## What the runner does when something goes wrong

| What happens | Result of the check |
| --- | --- |
| Wrong JSON, a wrong field, another `id`, a second line, a line that is too long, wrong facts | failed: `error-protocol` |
| The process ends | failed: `crash`, with the end of stderr |
| No answer in time | failed: `time-limit` |
| A result that the runner can't judge in the same time | not decided. That is no failure of the product, but the run fails |
| The file with facts is too large | failed: `error-limit` |

The time of a question starts when the runner asks it, and ends when the runner has read the answer with its facts or its file. So
reading a very large answer counts too. Comparing it with the expected result has a time of its own.

In each case the runner stops the worker, starts a new one for the next question and goes on. After three starts in a row that
fail, it does not try again. On Unix the worker has a process group of its own, and the runner stops that whole group:
the worker and the processes that it started. On other systems it stops only the worker. It never touches another process.

A line that comes after its answer can arrive while the next question is open. Then that next check fails, because
nobody can tell which question the line belongs to.

There is one question at a time, and one worker for each product. At the end the runner closes stdin. The worker then has two
seconds to end by itself.
