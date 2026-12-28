---
title: How results are compared
nav_order: 7
permalink: /reports/
description: When a validation report, a set of new facts or a list of nodes counts as the expected one.
---

# How results are compared

Some checks have more than yes or no as their right answer: a validation report of SHACL, the new facts that rules give, or the
nodes that a node expression gives. A product gives its result, and the runner compares it with the expected one. A product never
compares anything itself.

## Validation reports

The comparison follows the rule of the W3C's
[test suite for SHACL](https://w3c.github.io/data-shapes/data-shapes-test-suite/), with two steps that are stricter.

| Point | Rule |
| --- | --- |
| What counts | `sh:conforms`, `sh:result`, and of each result `sh:focusNode`, `sh:resultPath`, `sh:value`, `sh:resultSeverity`, `sh:sourceShape`, `sh:sourceConstraint` and `sh:sourceConstraintComponent`. Everything else is ignored, also `sh:detail`. |
| How often | The same result twice is two results. |
| `sh:resultMessage` | Only a text that occurs in the expected report counts. Then it must be there, in the same result. |
| Paths | They are compared by their structure. |
| `sh:conformanceDisallows` | *Stricter:* it counts if the expected report has it. |
| Blank nodes | They can have other labels, with one mapping for the whole report. *Stricter:* a blank node of the input must be the right one; see below. |

A report has exactly one node of the type `sh:ValidationReport`, with one `sh:conforms`. Its paths are complete and don't contain
themselves. Anything else is an error of the product.

If only `sh:conforms` is right, the check is not passed: it fails with `conformance-only`. The table of results shows this
apart. A product without reports can answer only whether the data conforms, and then gets this at best.

## New facts, and nodes

- For rules, the result is exactly the new facts. A fact that was already in the data is one too many.
  The graph counts: a fact in the wrong graph is one too many, and the right one is missing.
- For a node expression, the result is a list of nodes. The check says whether their order counts. How often a node is there always counts.

## Which blank node is it?

A shape often has no name. Then a report says that a violation comes from "a blank node", and two shapes can't be told apart. So a product
gives its input back together with its result: the data in the graph `urn:conformance:data`, and the shapes or rules in the
graph `urn:conformance:shapes`, if they are another document. The same label means the same blank node in all these graphs. The
runner then looks whether the node has the same place in the input.

- Only the documents of the question belong in these graphs, without imports and without anything that the product added.
- If the input is missing, or is not the input of the suite, any blank node will do. The table and the report of the run then say
  that the identity of the blank nodes was not checked.
- `sh:sourceConstraint` is left out of this step, because products copy the constraint.

## When there is no result

Sometimes the right answer is that the shapes, the rules or the expression can't be used. Only the answer *failure* passes such a check. It means that
the product decided this. An exception that nobody expected, a file that can't be read or a time limit is never the right answer. The other way round,
a *failure* where a result is expected is a wrong answer.

## Limits

A result is input from outside. The runner keeps at most `ComparisonLimit::facts` facts, takes at most `ComparisonLimit::steps` steps, and
reads paths of at most 100 levels and 16 million characters together. A result beyond that fails with `error-limit`.
