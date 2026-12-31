---
title: Known failures
nav_order: 5
permalink: /known-failures/
description: A list of checks that a product fails for now, so that a change is seen at once.
---

# Known failures

A product that does not pass every check yet keeps a list of the checks that it fails. With the list, the run is green
as long as nothing changes. The file belongs to the product, not to the suite.

```toml
[[failure]]
check = "chain-1/entails"
result = "nothing-found"
reason = "Chains of subclasses are not there yet."
link = "https://example.org/issues/1"
```

| Field | Meaning |
| --- | --- |
| `check` | The id of the check: case, slash, name. |
| `result` | How it fails; see below. |
| `reason` | Why, for people. It is in the reports too. |
| `link` | Optional: where the work is followed. |

Known failures still run. The run fails when:

- the check passes. Then remove it from the list.
- the check fails in another way than the list says.
- the list names a check that the suite does not have, or names one twice.
- the check has an erratum. Such a check never fails, so there is nothing to know.

| `result` | Meaning |
| --- | --- |
| `wrong-answer` | The opposite of the right answer, or wrong facts. |
| `nothing-found` | The product found nothing, but there is something to find. |
| `conformance-only` | Whether the data conforms is right, but the [report](reports.md) is not. |
| `answer-to-another-question` | The plug-in is wrong: it answered something else. |
| `error-syntax` | The product says that a right document is wrong. |
| `error-limit` | A limit of the product, or of the comparison. |
| `error-internal` | Another error of the product. |
| `error-protocol` | The process did not follow the [protocol](process-protocol.md). |
| `crash` | A panic, or the end of the process. |
| `time-limit` | No answer in time. |

Use `Selection::known_failures` to give the list to the runner.

## All results as numbers

Some results don't make the run fail: "unsupported", and every answer to a check with an erratum. So a product can lose
something, say "unsupported" from then on, and the run stays green. The runner doesn't know either how many checks you expect.

If you want to see each change, say how many checks have which result:

```rust
use conformance_core::{index::CheckKind, judge::Grade};

let rules = rules.expected_results([
    (CheckKind::Consistent, Grade::PassedNothingFound, 1),
    (CheckKind::Entails, Grade::Passed, 3),
    (CheckKind::Entails, Grade::Unsupported, 1),
]);
```

A check then fails when its result is not in the list for its kind. When all checks ran, the numbers must be right too. If
not, the end of the output says so, and the run fails:

```text
error: example::owl2-rl: 2 checks of the kind entails have the result "passed", and not 3
```

A run of only some checks, such as `cargo test -- entails` or a run with `cargo nextest`, doesn't compare the numbers.

Without Rust, write the numbers in a file:

```toml
[[expected]]
kind = "entails"
result = "passed"
checks = 3
```

| `result` | Meaning |
| --- | --- |
| `passed` | The right answer. |
| `passed-nothing-found` | Right, but a product that does nothing passes these too. |
| `unsupported` | The product says that it does not do this. |
| `erratum-as-corrected`, `erratum-other`, `erratum-no-right-answer` | The check is wrong itself. The answer is the one of the correction, another one, or nobody knows what is right. |

A failure can't be in the file, since only the list of known failures excuses one. Give it to `conformance run` as
`--expected-results`, or to [pytest](python.md#run-it-with-pytest) as `expected_results`. In Rust `ExpectedResults::open` reads it.

The known failures are not in the numbers, because their list names each one. A failure that is not known stays a failure, also when it is
in the numbers.
