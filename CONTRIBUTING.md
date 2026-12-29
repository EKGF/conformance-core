# How to change this crate

You need Rust, and Python 3.11 or later for the workers in the tests. The toolchain is in `rust-toolchain.toml`.

## Until `conformance-profiles` is on crates.io

`Cargo.toml` asks crates.io for `conformance-profiles`. Until it is published there, Cargo needs a local copy. Clone
[it](https://github.com/EKGF/conformance-profiles) next to this folder, and write `.cargo/config.toml` here:

```toml
[patch.crates-io]
conformance-profiles.path = "../conformance-profiles"
```

This is the only way that we use. Git ignores the file, so it never gets into a commit or a package. A crate next to this one that uses
`conformance-core` by its path needs the same file, with the path from its own folder. Remove the file after the release.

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

Nothing can be released while `Cargo.toml` has `publish = false`. That is the gate. With an open gate every push to `main`
that passes CI becomes the next patch release, without a stored key: crates.io trusts the workflow `release.yml` of this repository. It does
that only for a crate that exists, and this crate needs `conformance-profiles`. So an owner does this once, in this order:

1. Release `conformance-profiles`, with the steps in its own `CONTRIBUTING.md`. Wait until crates.io has it.
2. Here, on `main` and before the first push: remove `.cargo/config.toml`, and run `cargo update --workspace`. `Cargo.lock` now has the source and
   the checksum of `conformance-profiles`. Commit it. Then run `python3 scripts/test_package.py`, which refuses changes that aren't committed.
3. Make the repository `EKGF/conformance-core`, push `main`, and set Pages to "GitHub Actions". Make the environments
   `github-pages` and `crates-io`, both only for `main`. The rules of `main` must allow the release workflow to add its signed
   commit with the version. Wait until CI passes on Linux, macOS and Windows. The gate stays closed until then: before
   the first push, no test ever ran on Windows.
4. On a branch: set `version = "0.0.1"` and `publish = ["crates-io"]`, run `cargo update --workspace`, let
   `docs/python.md` install the package with `pip install "conformance-core[pytest]"`, and commit. Then
   run `cargo publish` with your own key of crates.io, and push the tag `v0.0.1`.
5. On crates.io, in the settings of the crate, add a trusted publisher: owner `EKGF`, repository `conformance-core`, workflow
   `release.yml`, environment `crates-io`. Remove your key, and add a second owner to the crate.
6. On PyPI, in your account, add a pending publisher: project `conformance-core`, owner `EKGF`, repository `conformance-core`, workflow
   `wheels.yml`, environment `pypi`. It needs no key, but it doesn't reserve the name. Make the environment `pypi` here, only for
   tags `v*`.
7. Merge the branch. The workflow then releases 0.0.2, and starts `wheels.yml` on its tag. That builds the Python package for Linux, macOS and
   Windows, tests it, and publishes it. Add a second owner on PyPI too.

If `wheels.yml` stops halfway, start it again on the same tag. It skips the files that PyPI already has.
