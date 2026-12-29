---
title: The format of a suite
nav_order: 6
permalink: /index-format/
description: The file index.json, with the cases and checks of a suite, for tools in every language.
---

# The index of a suite

A suite is a folder with documents and one file `index.json`. The index says which cases and checks there are, where their
documents are, and what the right answer is. Every tool in every language reads the same file.

- [`index-example.json`](index-example.json) is a small index with every kind of check. The tests read it.
- [`../schema/index-1.schema.json`](../schema/index-1.schema.json) is a JSON Schema (draft 2020-12) of the format. A test compares it
  with the Rust types. The schema can't express every rule: the rules under "What must fit together" need a program.

## Words

- A **case** is a set of documents with one id. A **check** is one question about a case. Results are counted per check.
- A **profile** is the name of a part of a standard, such as `owl2-rl`. A **semantics** is named the same way.
- An **erratum** is a mistake in an official check. The official file is never changed.

## The file

UTF-8, two spaces of indentation, one line end after the last line, keys in the order of the tables, and nothing that is not in the
tables. Cases are sorted by id, byte by byte. So a small change gives a small difference.

Every field must be there. A value that may be missing is `null`.

| Top level | Value |
| --- | --- |
| `format` | `1`. A reader that meets another number stops, and says which number it found and which it knows |
| `suite` | Where the suite comes from |
| `cases` | The cases |
| `errata` | The mistakes that checks refer to |

| `suite` | Value |
| --- | --- |
| `id`, `title` | Name for programs, name for people |
| `source` | IRI of the source. For a draft: the address of one version of it |
| `retrieved` | The day of the copy, `YYYY-MM-DD`, or null |
| `licence` | IRI of the licence |
| `archive` | `file` (a name) and `sha256` of the official file that the cases were taken from, or null. A reader never opens it |

| Case | Value |
| --- | --- |
| `id` | Safe as the name of a folder. Made from the name: each run of other characters becomes one `-` |
| `name` | The exact name in the source, also with spaces. Reports show it where it differs from the id |
| `iri` | The IRI that the source gives to the case, or null |
| `title` | For people |
| `origin` | `w3c-approved`, `w3c-draft`, `own`, or `product` (recorded from a product) |
| `documents` | See below |
| `imports` | See below |
| `checks` | See below |

| Document | Value |
| --- | --- |
| `name` | Unique in the case |
| `path` | From the folder of the index, with `/` |
| `media_type` | Small letters, no parameters |
| `base` | The address at which the document was published, for relative IRIs, or null |
| `declared_encoding` | What the XML declaration of the file says, or null. The file itself is always UTF-8 |
| `sha256` | Checksum of the file |
| `derived_from` | null, or `document`, `part`, `tool` and `version` when the file is made from another document |

`part` says which part of the other document the file holds. null is the whole document, in another syntax. The parts are
`expected-report`, `expected-facts`, `expected-nodes` and `expected-solutions`: they hold the right answer to a check. A question never has such a document,
and it never stands for the document that it was made from.

| Import | Value |
| --- | --- |
| `iri` | The address in the import statement |
| `document` | The document with the content, or null |
| `reason` | null, or why there is no document |

A product never uses the network. So every import that a case needs is here, and the premise of each check reaches all of them. When
`document` is null, the document exists, but the suite doesn't have it, for instance because of its licence. A product goes on without it, and the
right answers are those without it.

## Checks

Every check has `id`, `kind`, the fields of its kind, `profiles` (at least one), `semantics` (may be empty),
`recognized_datatypes`, `errata` and `corrected`, in this order.

| `kind` | Own fields | Right when |
| --- | --- | --- |
| `consistent`, `inconsistent` | `premise`, `premise_alternatives` | the premise is, or is not, free of contradictions |
| `entails`, `not-entails` | the same, and `goal`, `goal_alternatives` | the goal follows, or does not follow |
| `closure` | the same as `entails` | the product gives exactly the facts of the goal |
| `read`, `refuse` | `document` | the document is accepted, or refused |
| `same` | `documents` (two) | both have the same content |
| `write` | `document`, `write_as` (media type) | the document, written in that syntax and read again, has the same content |
| `member`, `not-member` | `documents`, `profile` | all documents together are, or are not, in the profile |
| `conforms`, `violates` | `data`, `shapes`, `disallowed_severities`, `report` | the report says that the data conforms, or not, and is the expected one |
| `validate-fails` | `data`, `shapes`, `disallowed_severities` | the product says that the shapes can't be used |
| `derive` | `data`, `rules`, `facts` | the rules give exactly these new facts |
| `derive-fails` | `data`, `rules` | the product says that the rules can't be used |
| `evaluate` | `data`, `expression`, `focus`, `scope`, `ordered`, `by_value`, `nodes` | the expression gives exactly these nodes |
| `evaluate-fails` | `data`, `expression`, `focus`, `scope` | the product says that the expression can't be evaluated |
| `query` | `query`, `dataset`, `services`, `requires`, `form`, `ordered`, `reduced`, `calculated`, `result` | the query gives this result |
| `query-fails` | `query`, `dataset`, `services`, `requires` | the product says that the query fails |
| `update` | `update`, `dataset`, `services`, `requires`, `result` | the update gives this dataset |
| `update-fails` | `update`, `dataset`, `services`, `requires` | the product says that the update fails |
| `write-result` | as `query`, and `write_as` | the product writes this result in the format |

What some kinds ask exactly:

- `read` of an RDF syntax asks for the RDF graph, not for the ontology that the graph describes. `read` of an OWL syntax asks for the ontology.
- `same` asks whether both documents have the same content in this sense.
- `member` and `not-member` name every document that the label covers. Each document, except the imports, is an ontology of its own and
  is judged with its own imports. The documents are never merged. The label "member" holds when each of them is in the profile;
  "not-member" holds when at least one is not. Only documents that count are named, no alternatives.

The kinds from `conforms` to `evaluate-fails` are made for SHACL. Their own fields:

- `data`, `shapes` and `rules` name documents. Data and shapes can be the same document.
- `disallowed_severities` is a list of IRIs: results of these severities make the data not conform. null means what the standard says.
- `expression` and `focus` are pointers to nodes of the data. A pointer has a `start`, which is an IRI, and a `path`, which is a list of
  predicates to follow from there. So it can lead to a blank node. Each step has exactly one value. `focus` can be null.
- `scope` is a list of variables that have a value. Each has a `name`, without `?`, and a pointer as `value`.
- `ordered` says whether the order of the nodes counts.
- `by_value` is there only when literals are compared by value and datatype, and not by their text. It says why: the standard names no spelling for
  a value of this check. A check whose subject is the spelling itself never has it. Without this field the text counts.
- `report`, `facts` and `nodes` name the document with the expected result, in N-Quads or N-Triples. The result is in the default graph, except new
  facts of a named graph: they are in that graph. If the result has a
  blank node of the input, the document also has the input, in the graphs `urn:conformance:data` and `urn:conformance:shapes`. The second
  graph also holds rules, and is there only if they are a document of their own. A list of nodes is one blank node with the nodes as values of `rdf:_1`,
  `rdf:_2` and so on. [How results are compared](reports.md) says what counts.

The kinds from `query` on are made for SPARQL. A wrong query that must not be read at all has the kind `refuse`, not `query-fails`. Their own fields:

- `query` and `update` name the document with the text.
- `dataset` is a list of `graph` and `document`. `graph` is the name of the graph, or null for the default graph. A document with named graphs of its own
  is a whole dataset, and its `graph` is null. More documents for one graph are merged, and their blank nodes stay apart. `FROM <x>` means
  the graph `x` of this dataset.
- `services` is a list of `endpoint`, the address after `SERVICE`, and the `dataset` that it asks.
- `requires` is a list of IRIs: features that a product may leave out. A product without one of them may say that it doesn't support the check. A test of an
  extension names the extension here.
- `form` is `solutions`, `boolean` or `graph`: rows, yes or no, or the graph of `CONSTRUCT`.
- `ordered` says whether the order of the rows counts. It never counts for columns. `reduced` is for `SELECT REDUCED`: a row may be there less often, but at
  least once. Not both can be true.
- `calculated` is a list of the columns whose values come from a calculation, without `?`. There a value may have another spelling, such as `2.0` for `2.00`, also inside a triple term.
- `result` of an update is the whole dataset after it, as a list like `dataset`. A graph without facts doesn't count.
- `result` of the other kinds names a document. A graph is N-Quads or N-Triples. Rows, or yes or no, are facts in the
  [words of the W3C's tests](http://www.w3.org/2001/sw/DataAccess/tests/result-set#): one `rs:ResultSet` with `rs:resultVariable` for each column, and
  an `rs:solution` for each row, or with `rs:boolean`. If the order counts, each row has a number as `rs:index`, and rows with the same number may change places.
- `write_as` is the media type of the JSON, XML, CSV or TSV of query results. For CSV, `result` is a file in CSV, because CSV
  doesn't say what kind of term a value is.

[How results are compared](reports.md) says what counts.

`recognized_datatypes` says which datatypes have a meaning in this check. Some semantics, such as `rdfs11`, leave that open, and the right
answer depends on it.

- null: the semantics has no such choice, or fixes the set itself, as in OWL 2, SHACL and SPARQL. It is also null for each kind without a premise.
- A list of IRIs: exactly these are recognized, besides those that the semantics always requires. An empty list means only the required ones.

`corrected` is for a check with errata. It is the kind that is right, always the opposite of `kind`, or null when nobody can say. The opposite
of `conforms` is `violates`; the kinds after these two have none, so there it is always null.
Without errata it is null. The result of such a check is neither passed nor failed, but the report says whether the answer was the
corrected one, so that a change of answer is seen.

`premise` and `goal` name the document that counts. The alternatives hold the same content in other syntaxes, as the source claims.
A product gets the document that counts if it can read it, and otherwise the first alternative that it can read.

The premise is taken together with all `imports` of the case. So a case has only imports that every premise in it reaches, directly or through
another import. If two premises import different documents, make two cases. An import can lead back to the premise: that adds nothing. The index
doesn't say which document has which import statement. For the kinds with a result, the same holds for the shapes or the rules instead of the premise; import statements
in the data don't count. For `evaluate`, it is the data. Queries and updates have no imports. A `goal` has no imports, and for `member` and `not-member` a product looks at the import
statements of each document itself. No program checks this rule here, because the import statements can be in any format.

A case can have a document in N-Triples or N-Quads that is `derived_from` another document. The runner then compares the facts that a
product read with that file, so that a product does not have to judge itself.

## What must fit together

- Ids have at most 120 characters, only `A-Z a-z 0-9 . _ -`, and don't start with `.` or `-`. The id of a check is the id of its case, `/` and a name.
- Paths have at most 120 characters. Each part between two `/` follows the rule for ids. So no path leaves the folder.
- No two ids, and no two paths, differ only in capitals.
- Every document, import and erratum that is named exists in the case or the index. Nothing is named twice in one list.
- `recognized_datatypes` is sorted byte by byte, without repeats. Only a kind with a premise can have a list.
- `disallowed_severities` is sorted in the same way, and `scope` by name.
- An expected result is N-Quads or N-Triples, or CSV for a result written in CSV. If it is a `part`, it is the right one. It can also be a file of its own, with
  `derived_from` null. It is in no question and no import of the case, whatever it is made from.
- In `services`, `requires` and `calculated` nothing is there twice, and in a dataset no document twice for the same graph. A document in TriG has the
  `graph` null.
- Only rows can be `ordered`, `reduced` or `calculated`. A written result is never a graph, and in CSV and TSV it is never yes or no.
- `corrected` needs an erratum.
- A conversion is made from an original, not from another conversion.
- An import has a `document` or a `reason`, never both and never neither.
- No check asks about a document that is a `part`, and no import names one.
- `errata`: `id`, `class` (`wrong-label`, `wrong-file`, `missing-input` or `limit-of-syntax`), `reason` and `reference` (an IRI).

## Changes

A new field or a new kind needs a new `format` number, because a reader refuses what it doesn't know. A newer reader also reads the older
formats. So a suite keeps its number, and changes only when it uses something new. This holds from the first release on: until then,
format 1 itself still grows, and an older index stays readable.
