# conformance-core

**The shared part of conformance suites for graph standards: it reads the cases, asks a product, judges the answers and
writes the reports.**

A *conformance suite* is a set of small documents with questions, such as "does this follow from that?" or "is this
document wrong?". It shows how well a product follows a standard. This crate has what the suites for RDF, OWL, SHACL,
SPARQL and rules have in common. It has no cases of its own.

- A suite is a folder with an `index.json`, or the same files inside a crate. Every document has a checksum.
- Your product answers questions through one trait, in Rust, or as a process in any other language.
- Every check is a test of its own in `cargo test`, with a time limit. A crash is one failed check, not the end of the run.
- Passing by doing nothing shows. A product that finds nothing passes every check where there is nothing to find, so these
  are counted apart, and there is never one total.

## Where to start

| If you want to… | Read |
| --- | --- |
| See it work | [Test your product in ten minutes](https://ekgf.org/conformance-core/ten-minutes/) |
| Test a product in Rust | the example below |
| Test a product in Python | [Test a Python product](https://ekgf.org/conformance-core/python/) |
| Test a product in another language | [The protocol for processes](https://ekgf.org/conformance-core/process-protocol/) |
| Keep a list of checks that fail for now | [Known failures](https://ekgf.org/conformance-core/known-failures/) |
| Write a suite, or read one in another language | [The format of a suite](https://ekgf.org/conformance-core/index-format/) |

## Test a product

Put this in `tests/conformance.rs`, and `harness = false` for that test in `Cargo.toml`:

```rust,no_run
use conformance_core::judge::Answer;
use conformance_core::product::{Asked, FactSink, Product, ProductIdentity, Question, Reply};
use conformance_core::index::MediaType;
use conformance_core::runner::{Runner, Selection};
use conformance_core::suite::Suite;
use std::process::ExitCode;

struct MyReasoner;

impl Product for MyReasoner {
    fn identity(&self) -> Option<ProductIdentity> {
        Some(ProductIdentity { name: "my-reasoner".into(), version: "1.0.0".into(), iri: None })
    }

    fn reads(&self, media_type: &MediaType) -> bool {
        media_type.as_str() == "application/n-triples"
    }

    async fn answer(&self, question: &Question, facts: &mut FactSink) -> Reply {
        match &question.asked {
            Asked::Entailment { premise, .. } => {
                let document = premise.open().await.expect("the suite is not damaged");
                // A real reasoner adds what follows. This one only repeats the given facts.
                facts.send_all(document).await.expect("the facts are right");
                Reply::Facts { contradiction: false }
            }
            _ => Answer::Unsupported("it only looks for facts".into()).into(),
        }
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let suite = Suite::open_folder("suites/example").await.expect("the suite can be opened");
    let rules = Selection::new(&suite, "owl2-rl".parse().expect("this is a name"))
        .semantics("owl2-rdf-based-semantics".parse().expect("this is a name"));
    Runner::new(MyReasoner).select(rules).main().await
}
```

A product can answer *proved* or *not derived* itself. Or it sends the facts that it derived, and the runner looks for the goal
in them. Blank nodes may have other names, as long as one mapping fits for all of them. `FactSink::send_all` reads N-Quads. To send facts
without writing text first, make each one with `Fact::new` and use `FactSink::send`. `Question::sources` gives the premise and everything
that it imports, so a product need not follow `owl:imports` itself.

`cargo test --test conformance -- entails` runs only the tests with "entails" in their name. The usual options of
`cargo test` work, and so does `cargo nextest`. It starts a process for each test, so it shows no table and writes no reports.

## Results

| Result | Meaning |
| --- | --- |
| passed | The right answer. |
| passed, nothing found | The product found nothing, and there is nothing to find. |
| failed | A wrong answer, an error, a crash, or no answer in time. |
| conformance only | A SHACL product says rightly whether the data conforms, but its report is not the expected one. It counts as failed. |
| known failure | It fails in the way that your list says. |
| unsupported | The product does not claim to do this. |
| erratum | The check itself is wrong, so it says nothing about the product. |
| not judged | The suite is damaged, or the runner broke down. The run fails. |

`Runner::reports` writes a report for each product and profile in [EARL](https://www.w3.org/TR/EARL10-Schema/), the W3C's
vocabulary for test results, in Turtle. The same results always give the same file. A run of only some checks writes none.

## Names of profiles

A check counts for one or more *profiles*, such as `owl2-el`. The names come from the crate
[`conformance-profiles`](https://ekgf.org/conformance-profiles/). Some of them
are drafts, which can still change; the feature `drafts` adds those. A suite can use a name that is not in the list. Its checks run
as always, the table has a note, and the report has the name without an address. `Index::unlisted_profiles` gives all of them.

## Limits

- The runner can't stop a product in the same process that keeps computing without a pause. The check fails in time and the run
  goes on, but the thread stays until the end. A product that runs as a process of its own is really stopped.
- Comparing facts with many blank nodes that look alike can take very long. There is a limit, `Runner::comparison_limit`, and a
  check that meets it fails with `error-limit`.
- Reading, comparing and judging cover N-Triples and N-Quads of RDF 1.1 and 1.2. Every other format is read by the product.

## Licence

- **The code and the data, such as the example suite:** [MIT](https://github.com/EKGF/conformance-core/blob/main/LICENSE).
- **The texts: this page, `CONTRIBUTING.md` and the pages in `docs/`:** [CC BY-SA 4.0](https://github.com/EKGF/conformance-core/blob/main/LICENSE-CC-BY-SA-4.0.txt). The examples of code in them are MIT too, so
  you can copy them into your product.
