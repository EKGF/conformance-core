# How to change this crate

You need Rust, and Python 3.11 or later for the workers in the tests. The toolchain is in `rust-toolchain.toml`.

## With a local copy of `conformance-profiles`

Cargo takes `conformance-profiles` from crates.io. To work on both at once, clone
[it](https://github.com/EKGF/conformance-profiles) next to this folder, and write `.cargo/config.toml` here:

```toml
[patch.crates-io]
conformance-profiles.path = "../conformance-profiles"
```

Git ignores the file, so it never gets into a commit or a package. But Cargo then takes the source and the checksum of the crate out
of `Cargo.lock`. Don't commit that change. A crate next to this one that uses a local copy of `conformance-core` needs the same file, with the
paths from its own folder.

## Test

```sh
cargo fmt --all --check
cargo clippy --lib --tests --examples --all-features -- -D warnings
cargo test
cargo test --all-features
python3 -B -m unittest discover -s scripts/tests
grapharch build --offline --strict . --output output/grapharch
python3 -B scripts/check_site.py output/grapharch/site
```

CI runs the scripts and the workers with Python 3.11 and with the newest one. To do that here:

```sh
uv run --no-project --python 3.11 python -B -m unittest discover -s scripts/tests
```

`cog install-hook commit-msg` makes Git check the message, the format and Clippy at every commit.

## Files that come from others

| File | Made from | How |
| --- | --- | --- |
| `schema/index-1.schema.json` | the types in `src/index` | `UPDATE_SCHEMA=1 cargo test --lib the_schema_file` |
| `tests/suites/example` | `scripts/example_suite.py` | `python3 scripts/example_suite.py` |
| `tests/expected/*.ttl` | a run of the example suite | `UPDATE_EXPECTED=1 cargo test --test reports` |
| the code in `docs/ten-minutes.md` | `tests/ten_minutes.rs` | by hand; a test compares them |

Look at the difference before you commit it: these files are what others rely on.

## Rules

- The format of a suite has a number. A change that an older reader does not understand gets the next number.
- The protocol for processes has a number too. `docs/process-protocol.md` is the rule, and tests compare it with the code.
- Suites keep a checksum of each document. So Git never changes line ends here; see `.gitattributes`.
- Tests of processes stop only processes that they started, by their number and never by their name.

## The website

[GraphArch](https://github.com/EKGF/grapharch) makes <https://ekgf.org/conformance-core/> from `docs`, with its latest release at each
push to `main` and once a day.

## Release

Every push to `main` that passes CI becomes the next patch release. `publish = ["crates-io"]` in `Cargo.toml` is the gate: with
`publish = false` nothing can be released.

The workflow `release.yml` writes the version, makes the tag and the release on GitHub, and publishes the crate. Then it starts
`wheels.yml` on the tag. That builds the Python package for Linux, macOS and Windows, tests it, and publishes it. No key is stored. Instead,
both registries trust these workflows:

| Registry | Owner | Repository | Workflow | Environment |
| --- | --- | --- | --- | --- |
| crates.io | `EKGF` | `conformance-core` | `release.yml` | `crates-io`, only for `main` |
| PyPI | `EKGF` | `conformance-core` | `wheels.yml` | `pypi`, only for tags `v*` |

If `release.yml` stops after it made the tag, starting it again does nothing. Repair the cause; the next push to `main` releases the
next version. If `wheels.yml` stops halfway, start it again on the same tag. It skips the files that PyPI already has.
