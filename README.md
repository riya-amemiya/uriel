# uriel

URL parser of the [URL Standard](https://url.spec.whatwg.org/). It parses an absolute URL, resolves a relative reference against a base, and keeps the URL in its serialized form. The crate has no `unsafe`, and its only dependency is [`runicode`](https://crates.io/crates/runicode), which holds the Unicode 17.0.0 data of international domain names.

## Installation

```bash
cargo add uriel
```

## Usage

```rust
use uriel::{Host, ParseError, Url};

fn main() -> Result<(), ParseError> {
    let url = Url::parse("HTTPS://user@B\u{fc}cher.example:443/a/../b c?q#top")?;
    assert_eq!(url.as_str(), "https://user@xn--bcher-kva.example/b%20c?q#top");
    assert_eq!(url.host(), Some(Host::Domain("xn--bcher-kva.example")));
    assert_eq!(url.port_or_known_default(), Some(443));

    let next = url.join("../c?page=2")?;
    assert_eq!(next.as_str(), "https://user@xn--bcher-kva.example/c?page=2");
    Ok(())
}
```

## Contents

| Item | Contents |
| --- | --- |
| `Url::parse`, `str::parse` | Parse an absolute URL |
| `Url::join` | Resolves a relative reference against the URL |
| `as_str`, `scheme`, `username`, `password`, `host_str`, `host`, `port`, `port_or_known_default`, `path`, `query`, `fragment` | The serialized URL and its components, as slices of one string |
| `set_scheme`, `set_username`, `set_password`, `set_host`, `set_port`, `set_path`, `set_query`, `set_fragment` | Replace one component as the setters of the URL Standard do, and return `false` for a value or a URL that the standard refuses |
| `Host` | The host as a domain, an IPv4 address, or an IPv6 address |
| `ParseError` | The reason for which a URL is refused |

A domain under `http`, `https`, `ws`, `wss`, `ftp`, or `file` is percent-decoded and written in ASCII. A domain with a character outside ASCII is mapped and checked as [UTS #46](https://www.unicode.org/reports/tr46/) describes and written with Punycode. A domain in ASCII is lowercased, and its Punycode labels are kept without a check, as the URL Standard says for a parser. An IPv4 address is read in decimal, octal, or hexadecimal with one to four parts, and an IPv6 address is written in lowercase with its longest run of zeros compressed. The path, the query, the fragment, and the credentials are percent-encoded each with its own set of characters. [docs/architecture.md](https://github.com/riya-amemiya/uriel/blob/main/docs/architecture.md) explains how the modules work.

## Tests

`cargo test` runs the unit tests, every row of `urltestdata.json` of [web-platform-tests](https://github.com/web-platform-tests/wpt/tree/master/url), as it was on December 25, 2026, and the rows of `setters_tests.json` for the setters of the crate, as it was on December 31, 2026. The files and their license are in `tests/data`.

## Benchmark

```bash
cargo bench
```

It prints the times of this crate next to those of the [`url`](https://crates.io/crates/url) crate. The `benchmark` label on a pull request runs the same benchmark on its base and its head.

## Fuzzing

```bash
cargo +nightly install cargo-fuzz --locked
cargo +nightly fuzz run url
```

The target parses and joins the input, replaces each component, and checks that each result is ASCII text that parses to itself, except that the text after a change to the scheme `file` only has to parse.

## License

[MIT](LICENSE). The test data under `tests/data` is under the 3-Clause BSD License.
