use std::collections::HashMap;
use std::iter::Peekable;
use std::str::Chars;

use uriel::{ParseError, Url};

const DATA: &str = include_str!("data/urltestdata.json");

type Row = HashMap<String, Option<String>>;

struct Reader<'a> {
    rest: Peekable<Chars<'a>>,
}

impl Reader<'_> {
    fn next(&mut self) -> char {
        self.rest.next().expect("the test data ends early")
    }

    fn token(&mut self) -> char {
        while self
            .rest
            .next_if(|c| c.is_whitespace() || *c == ',')
            .is_some()
        {}
        self.next()
    }

    fn unit(&mut self) -> u32 {
        (0..4).fold(0, |unit, _| {
            unit << 4 | self.next().to_digit(16).expect("a hexadecimal digit")
        })
    }

    fn escaped(&mut self) -> char {
        match self.next() {
            'b' => '\u{8}',
            'f' => '\u{c}',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'u' => {
                let high = self.unit();
                if !(0xd800..0xdc00).contains(&high) {
                    return char::from_u32(high).unwrap_or(char::REPLACEMENT_CHARACTER);
                }
                let mut ahead = self.rest.clone();
                if ahead.next() != Some('\\') || ahead.next() != Some('u') {
                    return char::REPLACEMENT_CHARACTER;
                }
                let mut ahead = Reader { rest: ahead };
                let low = ahead.unit();
                if !(0xdc00..0xe000).contains(&low) {
                    return char::REPLACEMENT_CHARACTER;
                }
                self.rest = ahead.rest.clone();
                char::from_u32(0x1_0000 + ((high - 0xd800) << 10 | (low - 0xdc00)))
                    .expect("a surrogate pair")
            }
            c => c,
        }
    }

    fn string(&mut self) -> String {
        let mut text = String::new();
        loop {
            match self.next() {
                '"' => return text,
                '\\' => text.push(self.escaped()),
                c => text.push(c),
            }
        }
    }

    fn value(&mut self) -> Option<String> {
        assert_eq!(self.token(), ':');
        match self.token() {
            '"' => Some(self.string()),
            first => {
                let mut word = String::from(first);
                while let Some(c) = self.rest.next_if(char::is_ascii_lowercase) {
                    word.push(c);
                }
                (word != "null").then_some(word)
            }
        }
    }

    fn row(&mut self) -> Row {
        let mut row = Row::new();
        loop {
            match self.token() {
                '}' => return row,
                '"' => {
                    let key = self.string();
                    let value = self.value();
                    assert_eq!(row.insert(key, value), None);
                }
                c => panic!("{c} starts no key"),
            }
        }
    }
}

fn rows() -> Vec<Row> {
    let mut reader = Reader {
        rest: DATA.chars().peekable(),
    };
    assert_eq!(reader.token(), '[');
    let mut rows = Vec::new();
    loop {
        match reader.token() {
            ']' => return rows,
            '"' => drop(reader.string()),
            '{' => rows.push(reader.row()),
            c => panic!("{c} starts no row"),
        }
    }
}

fn text<'a>(row: &'a Row, key: &str) -> Option<&'a str> {
    row.get(key)?.as_deref()
}

fn parsed(row: &Row) -> Result<Url, ParseError> {
    let input = text(row, "input").expect("a row without an input");
    match text(row, "base") {
        Some(base) => Url::parse(base)?.join(input),
        None => Url::parse(input),
    }
}

fn check(getter: &str, read: impl Fn(&Url) -> String) {
    let wrong: Vec<_> = rows()
        .iter()
        .filter_map(|row| {
            let expected = text(row, getter)?;
            let actual = parsed(row).map(|url| read(&url));
            (actual.as_deref() != Ok(expected)).then(|| {
                format!(
                    "{:?} on {:?} gives {actual:?} instead of {expected:?}",
                    text(row, "input"),
                    text(row, "base")
                )
            })
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn refused(relative_to: Option<&str>) -> Vec<String> {
    let inputs: Vec<_> = rows()
        .iter()
        .filter(|row| {
            row.contains_key("failure")
                && text(row, "base").is_none()
                && text(row, "relativeTo") == relative_to
        })
        .filter_map(|row| text(row, "input").map(str::to_owned))
        .collect();
    assert_ne!(inputs, Vec::<String>::new());
    inputs
}

fn joins(base: &str, input: &str) -> bool {
    Url::parse(base).is_ok_and(|base| base.join(input).is_ok())
}

fn joins_a_path(input: &str) -> bool {
    joins("http://example.com/a/b?q#f", input) || joins("https://example.com/a/b?q#f", input)
}

#[test]
fn every_base_parses() {
    for row in rows() {
        if let Some(base) = text(&row, "base") {
            assert!(Url::parse(base).is_ok(), "{base:?}");
        }
    }
}

#[test]
fn a_row_with_a_failure_does_not_parse() {
    let wrong: Vec<_> = rows()
        .iter()
        .filter(|row| row.contains_key("failure"))
        .filter_map(|row| parsed(row).ok().map(|url| (row.clone(), url)))
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn an_input_that_no_base_helps_does_not_parse_against_a_base() {
    for input in refused(None) {
        assert!(!joins_a_path(&input), "{input:?}");
        assert!(!joins("about:blank", &input), "{input:?}");
    }
}

#[test]
fn an_input_that_every_base_helps_parses_against_an_opaque_path() {
    for input in refused(Some("any-base")) {
        assert!(joins_a_path(&input), "{input:?}");
        assert!(joins("about:blank", &input), "{input:?}");
    }
}

#[test]
fn an_input_that_needs_a_base_with_a_path_does_not_parse_against_an_opaque_path() {
    for input in refused(Some("non-opaque-path-base")) {
        assert!(joins_a_path(&input), "{input:?}");
        assert!(!joins("about:blank", &input), "{input:?}");
    }
}

#[test]
fn as_str_returns_the_href() {
    check("href", |url| url.as_str().to_owned());
}

#[test]
fn the_href_parses_to_itself() {
    check("href", |url| {
        Url::parse(url.as_str()).map_or_else(|error| error.to_string(), |url| url.to_string())
    });
}

#[test]
fn scheme_returns_the_protocol_without_its_colon() {
    check("protocol", |url| format!("{}:", url.scheme()));
}

#[test]
fn username_returns_the_username() {
    check("username", |url| url.username().to_owned());
}

#[test]
fn password_returns_the_password() {
    check("password", |url| {
        url.password().unwrap_or_default().to_owned()
    });
}

#[test]
fn host_str_returns_the_hostname() {
    check("hostname", |url| {
        url.host_str().unwrap_or_default().to_owned()
    });
}

#[test]
fn host_str_and_port_make_the_host() {
    check("host", |url| {
        let host = url.host_str().unwrap_or_default();
        url.port()
            .map_or_else(|| host.to_owned(), |port| format!("{host}:{port}"))
    });
}

#[test]
fn port_returns_the_port() {
    check("port", |url| {
        url.port().map_or_else(String::new, |port| port.to_string())
    });
}

#[test]
fn path_returns_the_pathname() {
    check("pathname", |url| url.path().to_owned());
}

#[test]
fn query_returns_the_search_without_its_question_mark() {
    check("search", |url| match url.query() {
        None | Some("") => String::new(),
        Some(query) => format!("?{query}"),
    });
}

#[test]
fn fragment_returns_the_hash_without_its_number_sign() {
    check("hash", |url| match url.fragment() {
        None | Some("") => String::new(),
        Some(fragment) => format!("#{fragment}"),
    });
}
