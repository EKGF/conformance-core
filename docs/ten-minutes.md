---
title: Test your product in ten minutes
nav_order: 2
permalink: /ten-minutes/
description: From nothing to a table of results and a report, with a tiny product and a small suite.
---

# Test your product in ten minutes

You make a small Rust project with a tiny product: a reasoner with one rule. Then you ask it the nine questions of the
example suite, and see what it can do and what it can't. After that, put your own product in its place.

You need [Rust](https://rust-lang.org/tools/install/) and Git. If your product is not written in Rust, read this page
first and then [the protocol for processes](process-protocol.md).

## 1. Make a project

```sh
cargo new --lib try-conformance
cd try-conformance
cargo add --dev conformance-core
cargo add --dev tokio --features macros,rt-multi-thread
```

Take the example suite from the repository:

```sh
git clone --depth 1 https://github.com/EKGF/conformance-core ../conformance-core
mkdir suites
cp -R ../conformance-core/tests/suites/example suites/example
```

A suite is a folder with documents and a file `index.json`. The index has the questions, the right answers, and a checksum of
each document.

## 2. Say that this test has its own `main`

Add this at the end of `Cargo.toml`:

```toml
[[test]]
name = "conformance"
harness = false
```

## 3. Write the plug-in

Make an empty file `tests/known-failures.toml`. Then put this in `tests/conformance.rs`:

```rust
use {
    conformance_core::{
        index::MediaType,
        judge::Answer,
        known::KnownFailures,
        product::{Asked, FactSink, Product, ProductIdentity, Question, Reply},
        rdf::{Fact, FactReader, FactSyntax, Term},
        runner::{Runner, Selection},
        suite::Suite,
    },
    std::{collections::HashSet, process::ExitCode},
};

const TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const SUBCLASS: &str = "http://www.w3.org/2000/01/rdf-schema#subClassOf";

/// The product: a set of facts and one rule.
#[derive(Default)]
struct TinyRules {
    facts: HashSet<Fact>,
}

impl TinyRules {
    /// If x is a C, and every C is a D, then x is a D.
    fn apply(&mut self) {
        loop {
            let mut new = Vec::new();
            for fact in self.facts.iter().filter(|f| is(&f.predicate, TYPE)) {
                for rule in self.facts.iter().filter(|r| {
                    is(&r.predicate, SUBCLASS) && r.subject == fact.object
                }) {
                    let mut more = fact.clone();
                    more.object = rule.object.clone();
                    new.push(more);
                }
            }
            let before = self.facts.len();
            self.facts.extend(new);
            if self.facts.len() == before {
                return;
            }
        }
    }
}

fn is(term: &Term, iri: &str) -> bool {
    matches!(term, Term::Iri(name) if name.as_str() == iri)
}

/// The plug-in: it translates between the questions and the product.
struct Plugin;

impl Product for Plugin {
    fn identity(&self) -> Option<ProductIdentity> {
        Some(ProductIdentity {
            name:    "tiny-rules".into(),
            version: "0.1.0".into(),
            iri:     None,
        })
    }

    fn reads(&self, media_type: &MediaType) -> bool {
        media_type.as_str() == "application/n-triples"
    }

    async fn answer(&self, question: &Question, facts: &mut FactSink) -> Reply {
        let (Asked::Consistency { premise } |
        Asked::Entailment { premise, .. } |
        Asked::Closure { premise }) = &question.asked
        else {
            return Answer::Unsupported("it only reasons".into()).into();
        };
        let mut product = TinyRules::default();
        let document = premise.open().await.expect("the suite is right");
        let mut reader = FactReader::new(document, FactSyntax::NTriples);
        while let Some(fact) = reader.next().await.expect("the facts are right")
        {
            product.facts.insert(fact);
        }
        product.apply();
        for fact in product.facts {
            if facts.send(fact).await.is_err() {
                break; // Too many facts. The runner knows, and says so.
            }
        }
        Reply::Facts { contradiction: false }
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let suite = Suite::open_folder("suites/example")
        .await
        .expect("the suite can be opened");
    let known = KnownFailures::open("tests/known-failures.toml")
        .await
        .expect("the list can be read");
    let rules = Selection::new(&suite, "owl2-rl".parse().expect("a name"))
        .semantics("owl2-rdf-based-semantics".parse().expect("a name"))
        .known_failures(known);
    Runner::new(Plugin)
        .select(rules)
        .reports("target/conformance")
        .main()
        .await
}
```

It has three parts:

- `TinyRules` is the product. It knows nothing about tests.
- `Plugin` gives the documents to the product, and sends the facts that come out back to the runner. The runner looks for the
  goal in the facts, so the question never points to the expected answer.
- `main` chooses the checks: those of the profile `owl2-rl`, with the meaning of RDF-Based Semantics.

## 4. Run it

```sh
cargo test --test conformance
```

Two of the nine checks fail. The end of the output tells why:

```text
---- example::owl2-rl::owl2-rdf-based-semantics::entails::import-1/entails ----
failed: nothing-found
case: Import 1: cats
the check expects: entails
the answer was: not derived
1 facts missing
  <urn:example:Tom> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <urn:example:Animal> .
```

In this case one document imports another, and the plug-in reads only the premise. `question.sources()` gives both. The other failure,
`clash-1/inconsistent`, needs a rule that the product doesn't have.

## 5. Read the table

```text
example, profile owl2-rl, owl2-rdf-based-semantics: tiny-rules 0.1.0
kind of check  checks  passed  nothing found  failed  known failure  unsupported  erratum ok  erratum  not judged
consistent          1       0              1       0              0            0           0        0           0
inconsistent        1       0              0       1              0            0           0        0           0
entails             4       2              0       1              0            0           1        0           0
not-entails         2       0              2       0              0            0           0        0           0
closure             1       1              0       0              0            0           0        0           0
```

Look at **nothing found** first. The product found no contradiction where there is none, and that is right. But a product that does
nothing gets the same three points. So they are not in the column "passed", and there is no total.

**Erratum ok** is a check that is wrong itself. The product gave the answer that is right, and it does not count.

## 6. Write down what fails for now

Put the two failures in `tests/known-failures.toml`:

```toml
[[failure]]
check = "clash-1/inconsistent"
result = "nothing-found"
reason = "There is no rule for disjoint classes yet."

[[failure]]
check = "import-1/entails"
result = "nothing-found"
reason = "The plug-in does not read imports yet."
```

Run it again: the test passes, and the table counts two known failures. When you add the missing rule, the test fails until
you remove its line. So the list is never out of date. [Known failures](known-failures.md) has the details, and shows how the run
can also fail when your product says "unsupported".

## 7. Keep the report

The run wrote a file in `target/conformance` with each result, in Turtle. It uses EARL, the vocabulary of W3C for test results. The
same results always give the same file, so you can put it in Git and see what changes.

## 8. Now your own product

1. Replace `TinyRules` by your product.
2. Let `reads` say yes to every format that your product reads itself.
3. Answer `Unsupported` where your product claims nothing. That is not a failure.
4. Read all of `question.sources()`: the premise and everything that it imports.
5. Make the facts of your product with `Fact::new`, and send each with `facts.send`. If you have N-Quads, use `facts.send_all`.
6. If your product proves things, return `Answer::Proved` or `Answer::NotDerived`, and don't send any facts.
7. Take a real suite instead of the example. [The format of a suite](index-format.md) helps you to write your own.

Useful commands:

| Command | What it does |
| --- | --- |
| `cargo test --test conformance -- --list` | Lists the checks and runs none |
| `cargo test --test conformance -- entails` | Runs the checks with "entails" in the name |
| `cargo test --test conformance -- chain-1` | Runs one case |
