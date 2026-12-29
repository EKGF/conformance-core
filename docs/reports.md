---
title: How results are compared
nav_order: 7
permalink: /reports/
description: When a validation report, a set of new facts, a list of nodes or the result of a query counts as the expected one.
---

# How results are compared

Some checks have more than yes or no as their right answer: a validation report of SHACL, the new facts that rules give, the
nodes that a node expression gives, or the result of a query or an update in SPARQL. A product gives its result, and the runner compares it with the expected one. A product never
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
- Nodes are the same when they are the same term: `4` is not `4.0`. A check can say that literals are compared by value and datatype (`by_value` in the
  [index](index-format.md)), because the standard names no spelling. This is a property of the check, never of a product, and a product isn't told. Then:
  - Two literals are the same when they have the same datatype and their values are identical in the sense of XML Schema 1.1. So `4` and `4.0` as `xsd:decimal`
    are the same, but `4` as `xsd:integer` and `4.0` as `xsd:decimal` are not. This is also so inside a triple term.
  - `NaN` is the same as `NaN`. `0` and `-0` as `xsd:double` differ, and so do two times with another time zone.
  - A text that is no value of its datatype equals only itself. So does a literal with a datatype that XML Schema doesn't have, and one
    that is too long to read (1 MiB).
  - Languages are compared as always.
  - The table and the report of the run say that the check was compared by value, and why. So nobody takes it for an exact match.

## Rows

| Point | Rule |
| --- | --- |
| Columns | They go by their name. A column too few or too many is wrong, also when it has no values. The order of the columns never counts, also not in CSV and TSV. |
| How often | A row that is there twice is two rows. If the check says `reduced`, it may be there less often, but at least once. Rows with a blank node are counted for each group of rows that can be exchanged. If it depends on the choice inside such a group, the check is not decided. |
| Order | It counts only if the check says so. Rows that the query puts at the same place may change places. |
| No value | It is not the same as an empty text. Only CSV can't tell them apart. |
| Values | They are the same term: `1` is not `1.0`, and `"a"` is not `"a"@en`. Capitals in a language tag don't count. |
| Calculated values | In a column that the check names as `calculated`, a value may have another spelling, such as `2.0` for `2.00`. The datatype must be the same, and the values must be identical in the sense of XML Schema 1.1. This is also so inside a triple term. In CSV, which has no datatypes, the text shows whether it can be a number, a boolean, a duration, a date or a time. Nobody can see there which kind of number it was, so numbers are compared as numbers: `2`, `2.0` and `2.0E0` are the same, and so are `0` and `-0.0E0`. TSV has datatypes, and there they count. `24:00:00` is the start of the next day. A text that is no value of its datatype, such as `PT1.S` or `300` as `xsd:byte`, stays as it is and equals only itself. A number that is too large for `xsd:double` or `xsd:float` is `INF` or `-INF`, and one that is too small is `0` or `-0`. `0` and `-0` as `xsd:double` differ, and so do two times with another time zone. The check passes, and the reports name it. |
| Blank nodes | They can have other labels, with one mapping for the whole result. |

A result that the product wrote in JSON, XML, CSV or TSV is read by the runner, and then compared in the same way. A file that breaks the rules of its format is
a wrong answer. The runner refuses an XML file with a document type. Other members in JSON are ignored.

## The dataset after an update

Every graph must have exactly its facts, and no other graph may have any. A named graph without facts doesn't count, because not every product can keep one. Each
document of the expected result has a mapping of its own for blank nodes: two documents can't say that a blank node is in both, so nobody looks
at that.

## Which blank node is it?

A shape often has no name. Then a report says that a violation comes from "a blank node", and two shapes can't be told apart. So a product
gives its input back together with its result: the data in the graph `urn:conformance:data`, and the shapes or rules in the
graph `urn:conformance:shapes`, if they are another document (`Input::is_same` tells). The same label means the same blank node in all these graphs. The
runner then looks whether the node has the same place in the input.

- Only the documents of the question belong in these graphs, without imports and without anything that the product added.
- If the input is missing, or is not the input of the suite, any blank node will do. The table and the report of the run then say
  that the identity of the blank nodes was not checked.
- `sh:sourceConstraint` is left out of this step, because products copy the constraint.

## When there is no result

Sometimes the right answer is that the shapes, the rules or the expression can't be used, or that a query fails. Only the answer *failure* passes such a check. It means that
the product decided this. An exception that nobody expected, a file that can't be read or a time limit is never the right answer. The other way round,
a *failure* where a result is expected is a wrong answer.

## Limits

A result is input from outside. The runner keeps at most `ComparisonLimit::facts` facts, takes at most `ComparisonLimit::steps` steps, and
reads paths of at most 100 levels and 16 million characters together. A file with a written result has at most 64 MiB. A result with more than that fails with `error-limit`.

What is certain is said first: a row, a fact or a graph that is missing or extra whatever the blank nodes are, is a wrong answer, also when the search for the others takes too long.

Too many steps are something else. Then a result is there, but matching its blank nodes takes too long, or longer than the time limit of a question, and nobody knows whether it is the right one. The check
is **not decided**: neither passed nor failed. In EARL it is `earl:cantTell`, and the table counts it as not judged. The run then is not green, because a list of
[known failures](known-failures.md) can't have such a check.
