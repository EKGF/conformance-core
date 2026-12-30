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

## Test a product in Rust

This is a complete test. Its product repeats the facts that it gets, so it passes only what is easy. Put yours in `answer`.

```rust,no_run
use conformance_core::{index::MediaType, product::*, runner::*, suite::Suite};

struct Repeater;
impl Product for Repeater {
    fn identity(&self) -> Option<ProductIdentity> {
        Some(ProductIdentity { name: "repeater".into(), version: "1.0".into(), iri: None })
    }
    fn reads(&self, format: &MediaType) -> bool { format.as_str() == "application/n-triples" }
    async fn answer(&self, question: &Question, facts: &mut FactSink) -> Reply {
        for source in question.sources() {
            facts.send_all(source.open().await.unwrap()).await.unwrap();
        }
        Reply::Facts { contradiction: false }
    }
}

#[tokio::main]
async fn main() -> std::process::ExitCode {
    let suite = Suite::open_folder("suites/example").await.unwrap();
    let checks = Selection::new(&suite, "owl2-rl".parse().unwrap());
    Runner::new(Repeater).select(checks).main().await
}
```

Save it as `tests/conformance.rs`, add `tokio` with the features `macros` and `rt-multi-thread`, and say in `Cargo.toml` that this
test has its own `main`:

```toml
[[test]]
name = "conformance"
harness = false
```

`cargo test --test conformance` then shows each check, why four of them fail, and a table. The folder `suites/example` is
[in this repository](https://github.com/EKGF/conformance-core/tree/main/tests/suites/example).
[Ten minutes](https://ekgf.org/conformance-core/ten-minutes/) explains every step, with a product that has a rule.

## Test a product in Python

```python
from conformance_core import Facts, MediaType, PremiseQuestion, Worker


class Repeater(Worker):
    product, version = "repeater", "1.0"
    media_types = (MediaType("application/n-triples"),)

    def entailment(self, question: PremiseQuestion) -> Facts:
        return Facts(line for source in question.sources
                     for line in source.path.read_text("utf-8").splitlines())

    consistency = closure = entailment


if __name__ == "__main__":
    Repeater.main()
```

Save it as `repeater.py` and run it:

```sh
conformance run --suite suites/example --profile owl2-rl -- python repeater.py
```

Or see each check as a test in pytest. [Test a Python product](https://ekgf.org/conformance-core/python/) says how, and how to
install the package.

## Plug in your product

A product can answer *proved* or *not derived* itself. Or it sends the facts that it derived, and the runner looks for the goal
in them. Blank nodes may have other names, as long as one mapping fits for all of them. `FactSink::send_all` reads N-Quads. To send facts
without writing text first, make each one with `Fact::new` and use `FactSink::send`. `Question::sources` gives the premise and everything
that it imports, so a product need not follow `owl:imports` itself.

`cargo test --test conformance -- entails` runs only the tests with "entails" in their name. The usual options of
`cargo test` work, and so does `cargo nextest`. It starts a process for each test, so it shows no table and writes no reports.

A product in another language runs as a process, and answers questions line by line. [The protocol](https://ekgf.org/conformance-core/process-protocol/)
is small, and the command `conformance` runs it: `cargo install conformance-core --features command`.

## Add a suite

1. Make a folder with your documents, and an `index.json` that names the cases, the questions, the right answers and the
   checksum of each document. [The format](https://ekgf.org/conformance-core/index-format/) explains each field, and there is a
   [JSON Schema](https://github.com/EKGF/conformance-core/blob/main/schema/index-1.schema.json).
2. Check it, in a clone of this repository: `cargo run --example verify_suite -- <folder>`. This finds wrong checksums, names that don't exist
   and fields that contradict each other.
3. Open it with `Suite::open_folder`. Or put the files into a crate of your own and open them with `Suite::open_embedded`, so that
   others only need to add a dependency.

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

## No check is weakened in silence

A check that does not fully count is always visible. The table counts each of these apart, never in the column
"passed", and the reports name each one:

- **Known failures** still run. The run fails when one passes, or fails in another way than your list says. So the list
  can't hide a change. [More](https://ekgf.org/conformance-core/known-failures/)
- **Errata** are mistakes in a check. The suite names each one, with its reason and a reference, and the original file stays as it
  is. Such a check never counts as passed or failed.
- **Unsupported** is what the product says it doesn't do, and **not judged** is what a damaged suite makes impossible.

An erratum and "unsupported" don't make the run fail, unless you want that. With `Selection::expected_results` you say how
many checks should have which result, and anything else is an error.
[More](https://ekgf.org/conformance-core/known-failures/#all-results-as-numbers)

One thing passes with a remark. If a product does not give its input back with a validation report, nobody can see whether a blank node in the
report is the right one. The table then says for how many passed checks this was **not checked**, and the report says it at each one.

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

## More to read

| If you want to… | Read |
| --- | --- |
| See it work | [Test your product in ten minutes](https://ekgf.org/conformance-core/ten-minutes/) |
| Test a product in Python | [Test a Python product](https://ekgf.org/conformance-core/python/) |
| Test a product in another language | [The protocol for processes](https://ekgf.org/conformance-core/process-protocol/) |
| Keep a list of checks that fail for now | [Known failures](https://ekgf.org/conformance-core/known-failures/) |
| Write a suite, or read one in another language | [The format of a suite](https://ekgf.org/conformance-core/index-format/) |
| Know when a validation report is the expected one | [How results are compared](https://ekgf.org/conformance-core/reports/) |
| Change this crate | [CONTRIBUTING.md](https://github.com/EKGF/conformance-core/blob/main/CONTRIBUTING.md) |

## Licence

- **The code and the data, such as the example suite:** [MIT](https://github.com/EKGF/conformance-core/blob/main/LICENSE).
- **The texts: this page, `CONTRIBUTING.md` and the pages in `docs/`:** [CC BY-SA 4.0](https://github.com/EKGF/conformance-core/blob/main/LICENSE-CC-BY-SA-4.0.txt). The examples of code in them are MIT too, so
  you can copy them into your product.
