# AI Assistant Guide for uriel

## Project Overview

`uriel` is a Rust library that parses a URL as the
[URL Standard](https://url.spec.whatwg.org/) describes, resolves a relative
reference against a base, and keeps the URL in its serialized form.

| Path | Contents |
| --- | --- |
| `src/lib.rs` | `Url`, `Host`, and `ParseError` |
| `src/parse.rs` | The parser and the resolution of relative references |
| `src/host.rs` | Domains, opaque hosts, IPv4, and IPv6 |
| `src/idna.rs` | The mapping and the checks of UTS #46 |
| `src/punycode.rs` | Punycode |
| `src/encode.rs` | The sets of percent-encoding, and the decoder |
| `src/tests.rs`, `tests/wpt.rs` | The unit tests, and the comparison with web-platform-tests |
| `benches/speed.rs` | The times next to those of the `url` crate |
| `fuzz/` | The fuzz target `url`, a workspace of its own |

Read [`docs/architecture.md`](docs/architecture.md) before changing how data
flows, and update it in the same change. Read
[`docs/claude/ci.md`](docs/claude/ci.md) before changing a workflow, Dependabot,
or the Mergify rules, or when a CI job fails.

## Commands

```sh
cargo test
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo bench
cargo +nightly fuzz run url -- -runs=100000
```

## Code Conventions

- The crate has no `unsafe` and calls no C code.
- `runicode` is the only dependency and holds the Unicode data. `url` is a
  dev-dependency for the benchmark. A new dependency needs the approval of the
  maintainer and an exact version when it is a dev-dependency.
- The crate and each public type, variant, and function have a doc comment that
  says what it is or does and when it fails. A change of the behavior changes
  the doc comment with it. Source files carry no other comments. Add one only
  when the maintainer asks for it.
- Clippy pedantic passes with `-D warnings`. The lints that are off stand in
  `[lints.clippy]` of `Cargo.toml`, and no file adds an `#[allow]`.
- The result of a parse follows the URL Standard. Where the standard and the
  `url` crate differ, the standard decides, and a test names the case.
- A crafted URL never causes a panic or work that grows faster than the input.
- Code, tests, commits, and documentation are in English. Characters outside
  ASCII in tests are written as `\u{...}` escapes.
- A test checks one behavior and is named as a sentence.

## Pull Requests

- Commit messages and pull request titles follow Conventional Commits and are a
  single line.
- Put `!` before the colon of the title of a pull request that breaks the public
  API on purpose, such as `feat!: ...`. Without it the job `semver` fails.
- Open a pull request as soon as the change is written, formatted, and linted.
  CI runs the tests, the fuzzing, and CodeQL.
- Put the `benchmark` label on a pull request that changes the parser, the
  hosts, or the encoding, and compare the head with the base.
- Describe a change by what it does for this crate. No file, commit, or pull
  request names a project that depends on the crate.
- Only the maintainer pushes a version tag, because the tag publishes the crate.
