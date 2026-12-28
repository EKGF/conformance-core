---
title: Conformance core
nav_order: 1
permalink: /
description: The shared part of conformance suites for graph standards. It reads the cases, asks a product, judges the answers and writes the reports.
---

# Does your product follow the standard?

A **conformance suite** answers that question for one standard. It has small documents and a question about each: does this
follow from that? Is this document wrong? This library has what the suites for RDF, OWL, SHACL, SPARQL and rules
share: it reads the suite, asks your product, judges the answers and writes a report.

## Where do you want to start?

| I want to… | Read |
| --- | --- |
| see it work | [Test your product in ten minutes](ten-minutes.md) |
| test a product in Python | [Test a Python product](python.md) |
| test a product in another language | [The protocol for processes](process-protocol.md) |
| keep a list of what fails for now | [Known failures](known-failures.md) |
| write a suite, or read one in another language | [The format of a suite](index-format.md) |
| know when a validation report is the expected one | [How results are compared](reports.md) |
| look up a function | [The documentation of the crate](https://docs.rs/conformance-core) |

## What is special

- **Doing nothing is not a success.** Many questions have the answer "no, that does not follow". A product that never finds
  anything passes all of them. Here they have a column of their own, and there is never one total.
- **A wrong check is not your fault.** Official suites have mistakes. A suite can say so with an *erratum*, and the check does not count.
- **No check is weakened in silence.** Known failures, errata and what could not be checked are counted apart, in the table and in the
  reports. None of them hides in the number of passed checks.
- **A crash is one failed check.** The run goes on, and so it does when an answer takes too long.
- **Every language can take part.** A product runs in the same program, or as a process of its own.

## Names

A check belongs to one or more *profiles*, such as `owl2-el`: names for a standard, or for a part of one. The list with
all of them is [conformance-profiles](https://ekgf.org/conformance-profiles/).

The Enterprise Knowledge Graph Forum (EKGF) maintains this library.
