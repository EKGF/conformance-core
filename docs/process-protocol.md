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

Every field is always there. A field that has no meaning for the task is `null` or an empty list.

| Task | The question | Fields | Answers |
| --- | --- | --- | --- |
| `consistency` | Do the facts contradict each other? | `premise` | `consistent`, `inconsistent`, `none-found`, `facts` |
| `entailment` | Does the goal follow? | `premise`, `goal` | `proved`, `refuted`, `not-derived`, `facts` |
| `closure` | What follows? | `premise` | `facts` |
| `reading` | Read the document. | one of `documents` | `accepted`, `refused`, `facts` |
| `writing` | Read the document, write it in another format, and read that again. | one of `documents`, `write_as` | `facts` |
| `sameness` | Do both documents say the same? | two `documents` | `same`, `different` |
| `membership` | Is each document in the profile? | `documents`, `member_of` | `member`, `not-member` |

- `profile` and `semantics` say under which rules the question is asked. `semantics` is `null` if the meaning doesn't matter.
- `recognized_datatypes` is a list of IRIs or `null`; see [Recognized datatypes](#recognized-datatypes).
- `goal` can be `null`: then the product does not read any format that the goal has. The answer must then be `facts` or
  `unsupported`, and the runner looks for the goal.
- `path` is a file on this computer. Its name says nothing about the case. Do not change it.
- `base` is the address for relative names in the document. `declared_encoding` is the encoding that the document
  names itself; the file is always in UTF-8.
- `imports` are the documents that are imported, each with its `iri` and `document`. Do not load anything from the web. If an import
  statement names something that is not in `imports`, the document exists, but the suite doesn't have it: go on without it. If there is a premise,
  it reaches all of them, directly or through another import. So read the premise and each document in `imports`, and you have everything: you need
  not follow the import statements. An import can lead back to the premise. Then it has the same `path` and `base`, and you read it only once.
  Blank nodes of two documents are never the same. For `membership`, look at the import statements of each document yourself.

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
| `facts` | The facts are in the file; the runner finds the answer in them. | `contradiction`: true or false |
| `unsupported` | The product can't do this one. | `reason` |
| `error` | It went wrong. | `error`: `syntax`, `limit` or `internal`; `reason` |

Say honestly whether an answer is proven. The reports count "passed, nothing found" apart.

A document that is wrong on purpose is `refused`. The error `syntax` is for a document that should be right.

### The file with facts

Write the facts to the path in `facts`, as N-Quads or N-Triples in UTF-8, and close the file before you answer. For
reasoning, include the given facts and everything that follows. A literal may be the subject and a blank node the
predicate, because rules can produce such facts. For `writing`, these are the facts
that the product read back from what it wrote in the format `write_as`. The runner deletes the file.

## What the runner does when something goes wrong

| What happens | Result of the check |
| --- | --- |
| Wrong JSON, a wrong field, another `id`, a second line, a line that is too long, wrong facts | failed: `error-protocol` |
| The process ends | failed: `crash`, with the end of stderr |
| No answer in time | failed: `time-limit` |
| The file with facts is too large | failed: `error-limit` |

In each case the runner stops the worker, starts a new one for the next question and goes on. After three starts in a row that
fail, it does not try again. On Unix the worker has a process group of its own, and the runner stops that whole group:
the worker and the processes that it started. On other systems it stops only the worker. It never touches another process.

A line that comes after its answer can arrive while the next question is open. Then that next check fails, because
nobody can tell which question the line belongs to.

There is one question at a time, and one worker for each product. At the end the runner closes stdin. The worker then has two
seconds to end by itself.
