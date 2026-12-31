//! A URL parser of the [URL Standard](https://url.spec.whatwg.org/).
//!
//! [`Url::parse`] parses an absolute URL, and [`Url::join`] resolves a relative
//! reference against one. A [`Url`] keeps the URL in its serialized form, which
//! is ASCII text, and returns its components as slices of that text. No
//! function panics, whatever text it is given.
//!
//! ```
//! use uriel::{Host, ParseError, Url};
//!
//! let url = Url::parse("https://example.com:8443/docs/guide?page=2#top")?;
//! assert_eq!(url.host(), Some(Host::Domain("example.com")));
//! assert_eq!(url.port(), Some(8443));
//! assert_eq!(url.path(), "/docs/guide");
//! assert_eq!(url.query(), Some("page=2"));
//!
//! let logo = url.join("../images/logo.svg")?;
//! assert_eq!(logo.as_str(), "https://example.com:8443/images/logo.svg");
//!
//! assert_eq!(Url::parse("/docs"), Err(ParseError::RelativeUrlWithoutBase));
//! # Ok::<(), ParseError>(())
//! ```

mod encode;
mod host;
mod idna;
mod parse;
mod punycode;
#[cfg(test)]
mod tests;

use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::str::FromStr;

/// The reason why [`Url::parse`] or [`Url::join`] refuses a URL.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[non_exhaustive]
pub enum ParseError {
    /// The host is missing. A URL needs one under `http`, `https`, `ws`, `wss`,
    /// and `ftp`, and under a scheme that is not
    /// [special](Url#special-schemes) when it has credentials or a port. A
    /// domain that is empty once it is mapped to ASCII is missing too.
    EmptyHost,
    /// The host under a [special scheme](Url#special-schemes) is not a valid
    /// domain. [UTS #46](https://www.unicode.org/reports/tr46/) refuses it, its
    /// percent-decoded bytes are not UTF-8, or it holds a character that is
    /// forbidden in a domain, such as a space or `%`.
    IdnaError,
    /// The port is not a decimal number below 65536.
    InvalidPort,
    /// The last label of the host under a [special
    /// scheme](Url#special-schemes) is a number, but the host is not an IPv4
    /// address, as in `http://1.2.3.256/`.
    InvalidIpv4Address,
    /// The host starts with `[` but is not an IPv6 address in brackets.
    InvalidIpv6Address,
    /// The host under a scheme that is not [special](Url#special-schemes) holds
    /// a character that is forbidden in a host, such as a space or `<`.
    InvalidDomainCharacter,
    /// The input of [`Url::parse`] has no scheme. [`Url::join`] resolves such a
    /// relative reference against a base.
    RelativeUrlWithoutBase,
    /// The base of [`Url::join`] has an opaque path, as
    /// `mailto:user@example.com` has, and the input is neither an absolute URL
    /// nor a fragment.
    RelativeUrlWithCannotBeABaseBase,
    /// The serialized URL is longer than [`u32::MAX`] bytes.
    Overflow,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::EmptyHost => "empty host",
            Self::IdnaError => "invalid international domain name",
            Self::InvalidPort => "invalid port number",
            Self::InvalidIpv4Address => "invalid IPv4 address",
            Self::InvalidIpv6Address => "invalid IPv6 address",
            Self::InvalidDomainCharacter => "invalid domain character",
            Self::RelativeUrlWithoutBase => "relative URL without a base",
            Self::RelativeUrlWithCannotBeABaseBase => "relative URL with a cannot-be-a-base base",
            Self::Overflow => "URLs more than 4 GB are not supported",
        })
    }
}

impl std::error::Error for ParseError {}

/// The host of a URL, which [`Url::host`] returns.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Host<'a> {
    /// A domain. Under a [special scheme](Url#special-schemes) it is in
    /// lowercase ASCII, with Punycode for the labels that hold other
    /// characters. Under any other scheme it is the host as the input has it,
    /// with its controls and its characters outside ASCII percent-encoded, also
    /// when it reads like an IPv4 address.
    Domain(&'a str),
    /// An IPv4 address, which only a URL with a [special
    /// scheme](Url#special-schemes) has.
    Ipv4(Ipv4Addr),
    /// An IPv6 address, which stands between `[` and `]` in the URL.
    Ipv6(Ipv6Addr),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) enum HostKind {
    None,
    Domain,
    Ipv4(Ipv4Addr),
    Ipv6(Ipv6Addr),
}

/// A parsed URL in its serialized form.
///
/// A `Url` owns one string and the offsets of the components in it, so the
/// methods that return a component allocate nothing. Its [`Display`] output is
/// the text that [`Url::as_str`] returns.
///
/// # Special schemes
///
/// The URL Standard calls `http`, `https`, `ws`, `wss`, `ftp`, and `file`
/// special. The host of a URL with one of them is a domain or an IP address, a
/// `\` in the input separates path segments as `/` does, and the path always
/// starts with `/`.
///
/// Under any other scheme, the host is an IPv6 address or any text without the
/// characters that are forbidden in a host, and the path can be empty. When no
/// `/` follows the `:` of the scheme, as in `mailto:user@example.com`, the URL
/// has no host and an opaque path, and a fragment is the only relative reference
/// that [`Url::join`] resolves against it.
///
/// [`Display`]: fmt::Display
#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub struct Url {
    pub(crate) text: String,
    pub(crate) scheme_end: u32,
    pub(crate) username_end: u32,
    pub(crate) host_start: u32,
    pub(crate) host_end: u32,
    pub(crate) host: HostKind,
    pub(crate) port: Option<u16>,
    pub(crate) path_start: u32,
    pub(crate) query_start: Option<u32>,
    pub(crate) fragment_start: Option<u32>,
}

impl Url {
    /// Parses an absolute URL.
    ///
    /// Spaces and controls around the URL are dropped, and so are tabs and line
    /// breaks inside it. The scheme and a domain are written in lowercase, the
    /// default port of the scheme is dropped, `.` and `..` segments of the path
    /// are resolved, and the characters that a component cannot hold are
    /// percent-encoded.
    ///
    /// ```
    /// use uriel::Url;
    ///
    /// let url = Url::parse(" HTTPS://Example.com:443/a/../b c ")?;
    /// assert_eq!(url.as_str(), "https://example.com/b%20c");
    /// # Ok::<(), uriel::ParseError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns a [`ParseError`] when the input has no scheme, when its host or
    /// its port is not valid, or when the serialized URL would be longer than
    /// [`u32::MAX`] bytes.
    pub fn parse(input: &str) -> Result<Self, ParseError> {
        parse::parse(input, None)
    }

    /// Resolves a relative reference against this URL.
    ///
    /// An input with a scheme is parsed as [`Url::parse`] does, unless the
    /// scheme is [special](Url#special-schemes), is the one of this URL, and has
    /// no `//` after it. Such an input is resolved without its scheme. The
    /// result never takes the fragment of this URL.
    ///
    /// ```
    /// use uriel::Url;
    ///
    /// let base = Url::parse("https://example.com/docs/guide?page=2#top")?;
    /// assert_eq!(base.join("intro")?.as_str(), "https://example.com/docs/intro");
    /// assert_eq!(base.join("/about")?.as_str(), "https://example.com/about");
    /// assert_eq!(base.join("?page=3")?.as_str(), "https://example.com/docs/guide?page=3");
    /// assert_eq!(base.join("//example.org")?.as_str(), "https://example.org/");
    /// # Ok::<(), uriel::ParseError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns a [`ParseError`] when this URL has an opaque path and the input is
    /// neither an absolute URL nor a fragment, when the host or the port of the
    /// input is not valid, or when the serialized URL would be longer than
    /// [`u32::MAX`] bytes.
    pub fn join(&self, input: &str) -> Result<Self, ParseError> {
        parse::parse(input, Some(self))
    }

    /// The serialized URL.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The scheme in lowercase, without the `:` after it.
    #[must_use]
    pub fn scheme(&self) -> &str {
        &self.text[..self.scheme_end as usize]
    }

    /// The percent-encoded username, which is empty when the URL has none.
    #[must_use]
    pub fn username(&self) -> &str {
        self.text
            .get(self.scheme_end as usize + 3..self.username_end as usize)
            .unwrap_or_default()
    }

    /// The percent-encoded password, or `None` when the URL has none. Parsing
    /// drops an empty password, so `https://user:@example.com/` has none.
    #[must_use]
    pub fn password(&self) -> Option<&str> {
        (self.username_end < self.host_start
            && self.text.as_bytes()[self.username_end as usize] == b':')
            .then(|| &self.text[self.username_end as usize + 1..self.host_start as usize - 1])
    }

    /// The host as the serialized URL has it, with the brackets around an IPv6
    /// address, or `None` when the URL has no host, as in `file:///etc/hosts`.
    #[must_use]
    pub fn host_str(&self) -> Option<&str> {
        (self.host != HostKind::None)
            .then(|| &self.text[self.host_start as usize..self.host_end as usize])
    }

    /// The host as a domain or an IP address, or `None` when the URL has no
    /// host, as in `file:///etc/hosts`.
    ///
    /// ```
    /// use std::net::Ipv6Addr;
    /// use uriel::{Host, Url};
    ///
    /// let url = Url::parse("http://[::1]:8080/")?;
    /// assert_eq!(url.host(), Some(Host::Ipv6(Ipv6Addr::LOCALHOST)));
    /// assert_eq!(url.host_str(), Some("[::1]"));
    /// # Ok::<(), uriel::ParseError>(())
    /// ```
    #[must_use]
    pub fn host(&self) -> Option<Host<'_>> {
        match self.host {
            HostKind::None => None,
            HostKind::Domain => Some(Host::Domain(
                &self.text[self.host_start as usize..self.host_end as usize],
            )),
            HostKind::Ipv4(address) => Some(Host::Ipv4(address)),
            HostKind::Ipv6(address) => Some(Host::Ipv6(address)),
        }
    }

    /// The port, or `None` when the URL has none. Parsing drops the default port
    /// of the scheme, so `https://example.com:443/` has none.
    #[must_use]
    pub fn port(&self) -> Option<u16> {
        self.port
    }

    /// The port, or the default port of the scheme when the URL has none. The
    /// default is 80 for `http` and `ws`, 443 for `https` and `wss`, 21 for
    /// `ftp`, and `None` for any other scheme.
    #[must_use]
    pub fn port_or_known_default(&self) -> Option<u16> {
        self.port.or_else(|| parse::default_port(self.scheme()))
    }

    /// The percent-encoded path. It can be empty only under a scheme that is not
    /// [special](Url#special-schemes), as in `foo://host`.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.text[self.path_start as usize..self.path_end()]
    }

    /// The percent-encoded query without the `?` before it, or `None` when the
    /// URL has none. The query of `https://example.com/?` is `Some("")`.
    #[must_use]
    pub fn query(&self) -> Option<&str> {
        self.query_start
            .map(|start| &self.text[start as usize + 1..self.query_end()])
    }

    /// The percent-encoded fragment without the `#` before it, or `None` when the
    /// URL has none. The fragment of `https://example.com/#` is `Some("")`.
    #[must_use]
    pub fn fragment(&self) -> Option<&str> {
        self.fragment_start
            .map(|start| &self.text[start as usize + 1..])
    }

    /// Replaces the scheme.
    ///
    /// The scheme is written in lowercase, and a `:` in `scheme` ends it. A port
    /// that is the default port of the new scheme is dropped. The host and the
    /// path are kept as they are, so `http://localhost/` with the scheme `file`
    /// becomes `file://localhost/`, which [`Url::parse`] writes as `file:///`.
    ///
    /// Returns `false` and leaves the URL unchanged when `scheme` is not a
    /// scheme, when only one of the two schemes is
    /// [special](Url#special-schemes), when the new scheme is `file` and the URL
    /// has credentials or a port, when the old scheme is `file`, the new one is
    /// not, and the URL has no host, or when the result would be longer than
    /// [`u32::MAX`] bytes.
    ///
    /// ```
    /// use uriel::Url;
    ///
    /// let mut url = Url::parse("http://example.com:443/")?;
    /// assert!(url.set_scheme("https"));
    /// assert_eq!(url.as_str(), "https://example.com/");
    /// assert!(!url.set_scheme("mailto"));
    /// # Ok::<(), uriel::ParseError>(())
    /// ```
    pub fn set_scheme(&mut self, scheme: &str) -> bool {
        let mut with = parse::unbroken(scheme).into_owned();
        with.push(':');
        let Some(end) = parse::scheme_end(with.as_bytes()) else {
            return false;
        };
        with.truncate(end);
        with.make_ascii_lowercase();
        if parse::special(&with) != parse::special(self.scheme())
            || (with == "file" && self.has_credentials_or_port())
            || (with != "file" && self.scheme() == "file" && self.host == HostKind::None)
            || !self.splice(0, self.scheme_end as usize, &with)
        {
            return false;
        }
        self.username_end = self.username_end - self.scheme_end + end as u32;
        self.scheme_end = end as u32;
        self.set_port(self.port);
        true
    }

    /// Replaces the username, or removes it when `username` is empty.
    ///
    /// The username is percent-encoded, except that a `%` in it is kept, so a
    /// username that is already percent-encoded stays as it is.
    ///
    /// Returns `false` and leaves the URL unchanged when the URL has no host or
    /// its scheme is `file`, or when the result would be longer than
    /// [`u32::MAX`] bytes.
    ///
    /// ```
    /// use uriel::Url;
    ///
    /// let mut url = Url::parse("https://example.com/")?;
    /// assert!(url.set_username("user@home"));
    /// assert_eq!(url.as_str(), "https://user%40home@example.com/");
    ///
    /// let mut file = Url::parse("file:///etc/hosts")?;
    /// assert!(!file.set_username("user"));
    /// # Ok::<(), uriel::ParseError>(())
    /// ```
    pub fn set_username(&mut self, username: &str) -> bool {
        if self.keeps_credentials() {
            return false;
        }
        let from = self.scheme_end as usize + 3;
        let to = self.username_end as usize;
        let after = self.host_start as usize - to;
        let mut with = String::new();
        encode::push(&mut with, username, &encode::USERINFO);
        let named = with.len();
        if after == 0 && named > 0 {
            with.push('@');
        }
        let done = self.splice(from, to + usize::from(after == 1 && named == 0), &with);
        if done {
            self.username_end = (from + named) as u32;
        }
        done
    }

    /// Replaces the password, or removes it when `password` is `None` or empty.
    ///
    /// The password is percent-encoded, except that a `%` in it is kept, so a
    /// password that is already percent-encoded stays as it is.
    ///
    /// Returns `false` and leaves the URL unchanged when the URL has no host or
    /// its scheme is `file`, or when the result would be longer than
    /// [`u32::MAX`] bytes.
    ///
    /// ```
    /// use uriel::Url;
    ///
    /// let mut url = Url::parse("https://user:secret@example.com/")?;
    /// assert!(url.set_password(None));
    /// assert_eq!(url.as_str(), "https://user@example.com/");
    /// # Ok::<(), uriel::ParseError>(())
    /// ```
    pub fn set_password(&mut self, password: Option<&str>) -> bool {
        if self.keeps_credentials() {
            return false;
        }
        let from = self.username_end as usize;
        let to = self.host_start as usize;
        match password.filter(|password| !password.is_empty()) {
            Some(password) => {
                let mut with = String::with_capacity(password.len() + 2);
                with.push(':');
                encode::push(&mut with, password, &encode::USERINFO);
                with.push('@');
                self.splice(from, to, &with)
            }
            None if from > self.scheme_end as usize + 3 => self.splice(from, to, "@"),
            None => self.splice(from, to, ""),
        }
    }

    /// Replaces the host, or removes it when `host` is empty.
    ///
    /// The host is read as [`Url::parse`] reads it, so a domain is written in
    /// lowercase ASCII, and an IPv6 address stands in brackets. The first `/`,
    /// `?`, or `#` in `host`, or `\` under a [special
    /// scheme](Url#special-schemes), ends it. The host `localhost` is removed
    /// under the scheme `file`.
    ///
    /// Returns `false` and leaves the URL unchanged when the URL has an opaque
    /// path, when `host` is not valid or has a `:` outside brackets, when `host`
    /// is empty and the URL has credentials, a port, or a special scheme other
    /// than `file`, or when the result would be longer than [`u32::MAX`] bytes.
    /// [`Url::set_port`] replaces the port.
    ///
    /// ```
    /// use uriel::Url;
    ///
    /// let mut url = Url::parse("https://example.com:8443/docs")?;
    /// assert!(url.set_host("[::1]"));
    /// assert_eq!(url.as_str(), "https://[::1]:8443/docs");
    /// assert!(!url.set_host(""));
    /// # Ok::<(), uriel::ParseError>(())
    /// ```
    pub fn set_host(&mut self, host: &str) -> bool {
        if self.has_opaque_path() {
            return false;
        }
        let input = parse::unbroken(host);
        let name = &input[..parse::segment_end(&input, parse::special(self.scheme()))];
        if parse::port_colon(name).is_some() || (name.is_empty() && self.has_credentials_or_port())
        {
            return false;
        }
        let (from, to, slashes) = if self.has_authority() {
            (self.host_start, self.host_end, "")
        } else {
            (self.scheme_end + 1, self.path_start, "//")
        };
        let mut with = String::from(slashes);
        let Ok(kind) = parse::host(name, self.scheme(), &mut with) else {
            return false;
        };
        let Some(by) = self.replace(from as usize, to as usize, &with) else {
            return false;
        };
        self.host = kind;
        self.host_start = from + slashes.len() as u32;
        self.host_end = from + with.len() as u32;
        if !slashes.is_empty() {
            self.username_end = self.host_start;
        }
        self.move_path(by);
        true
    }

    /// Replaces the port, or removes it when `port` is `None` or the default port
    /// of the scheme.
    ///
    /// Returns `false` and leaves the URL unchanged when the URL has no host or
    /// its scheme is `file`, or when the result would be longer than
    /// [`u32::MAX`] bytes.
    ///
    /// ```
    /// use uriel::Url;
    ///
    /// let mut url = Url::parse("https://example.com/")?;
    /// assert!(url.set_port(Some(8443)));
    /// assert_eq!(url.as_str(), "https://example.com:8443/");
    /// assert!(url.set_port(Some(443)));
    /// assert_eq!(url.as_str(), "https://example.com/");
    /// # Ok::<(), uriel::ParseError>(())
    /// ```
    pub fn set_port(&mut self, port: Option<u16>) -> bool {
        if self.keeps_credentials() {
            return false;
        }
        let port = port.filter(|_| port != parse::default_port(self.scheme()));
        let with = port.map_or_else(String::new, |port| format!(":{port}"));
        let Some(by) = self.replace(self.host_end as usize, self.path_start as usize, &with) else {
            return false;
        };
        self.port = port;
        self.move_path(by);
        true
    }

    /// Replaces the path.
    ///
    /// The path starts with `/` whether or not `path` does, except that an empty
    /// `path` gives an empty path when the URL has a host and its scheme is not
    /// [special](Url#special-schemes). Its `.` and `..` segments are resolved,
    /// and it is percent-encoded with its `?` and `#`, except that a `%` in it is
    /// kept.
    ///
    /// Returns `false` and leaves the URL unchanged when the URL has an opaque
    /// path, or when the result would be longer than [`u32::MAX`] bytes.
    ///
    /// ```
    /// use uriel::Url;
    ///
    /// let mut url = Url::parse("https://example.com/docs?page=2")?;
    /// assert!(url.set_path("a/../what is this?"));
    /// assert_eq!(url.as_str(), "https://example.com/what%20is%20this%3F?page=2");
    ///
    /// let mut mail = Url::parse("mailto:user@example.com")?;
    /// assert!(!mail.set_path("/docs"));
    /// # Ok::<(), uriel::ParseError>(())
    /// ```
    pub fn set_path(&mut self, path: &str) -> bool {
        !self.has_opaque_path() && parse::with_path(self, path).map(|url| *self = url).is_ok()
    }

    /// Replaces the query, or removes it with its `?` when `query` is `None`.
    ///
    /// `query` is the text after the `?`, as [`Url::query`] returns it, so a `?`
    /// at its start becomes a part of the query. It is percent-encoded, except
    /// that a `%` in it is kept, and `Some("")` leaves the `?` alone.
    ///
    /// Returns `false` and leaves the URL unchanged when the result would be
    /// longer than [`u32::MAX`] bytes.
    ///
    /// ```
    /// use uriel::Url;
    ///
    /// let mut url = Url::parse("https://example.com/docs?page=2#top")?;
    /// assert!(url.set_query(Some("q=a b")));
    /// assert_eq!(url.as_str(), "https://example.com/docs?q=a%20b#top");
    /// assert!(url.set_query(None));
    /// assert_eq!(url.as_str(), "https://example.com/docs#top");
    /// # Ok::<(), uriel::ParseError>(())
    /// ```
    pub fn set_query(&mut self, query: Option<&str>) -> bool {
        let from = self.path_end();
        let set = if parse::special(self.scheme()) {
            &encode::SPECIAL_QUERY
        } else {
            &encode::QUERY
        };
        let Some(by) = self.replace(from, self.query_end(), &marked('?', query, set)) else {
            return false;
        };
        self.query_start = query.map(|_| from as u32);
        self.fragment_start = self.fragment_start.map(|start| start.wrapping_add(by));
        true
    }

    /// Replaces the fragment, or removes it with its `#` when `fragment` is
    /// `None`.
    ///
    /// `fragment` is the text after the `#`, as [`Url::fragment`] returns it, so a
    /// `#` at its start becomes a part of the fragment. It is percent-encoded,
    /// except that a `%` in it is kept, and `Some("")` leaves the `#` alone.
    ///
    /// Returns `false` and leaves the URL unchanged when the result would be
    /// longer than [`u32::MAX`] bytes.
    ///
    /// ```
    /// use uriel::Url;
    ///
    /// let mut url = Url::parse("https://example.com/docs#top")?;
    /// assert!(url.set_fragment(Some("the end")));
    /// assert_eq!(url.as_str(), "https://example.com/docs#the%20end");
    /// # Ok::<(), uriel::ParseError>(())
    /// ```
    pub fn set_fragment(&mut self, fragment: Option<&str>) -> bool {
        let from = self.query_end();
        let with = marked('#', fragment, &encode::FRAGMENT);
        if self.replace(from, self.text.len(), &with).is_none() {
            return false;
        }
        self.fragment_start = fragment.map(|_| from as u32);
        true
    }

    fn keeps_credentials(&self) -> bool {
        self.host_str().is_none_or(str::is_empty) || self.scheme() == "file"
    }

    fn has_credentials_or_port(&self) -> bool {
        self.host_start > self.scheme_end + 3 || self.port.is_some()
    }

    fn splice(&mut self, from: usize, to: usize, with: &str) -> bool {
        let Some(by) = self.replace(from, to, with) else {
            return false;
        };
        self.host_start = self.host_start.wrapping_add(by);
        self.host_end = self.host_end.wrapping_add(by);
        self.move_path(by);
        true
    }

    fn replace(&mut self, from: usize, to: usize, with: &str) -> Option<u32> {
        let before = self.text.len();
        let after = u32::try_from(before - (to - from) + with.len()).ok()?;
        self.text.replace_range(from..to, with);
        Some(after.wrapping_sub(before as u32))
    }

    fn move_path(&mut self, by: u32) {
        self.path_start = self.path_start.wrapping_add(by);
        self.query_start = self.query_start.map(|start| start.wrapping_add(by));
        self.fragment_start = self.fragment_start.map(|start| start.wrapping_add(by));
    }

    pub(crate) fn has_opaque_path(&self) -> bool {
        self.text.as_bytes().get(self.scheme_end as usize + 1) != Some(&b'/')
    }

    pub(crate) fn has_authority(&self) -> bool {
        self.text[self.scheme_end as usize..].starts_with("://")
    }

    pub(crate) fn prefix_end(&self) -> usize {
        if self.has_authority() {
            self.path_start as usize
        } else {
            self.scheme_end as usize + 1
        }
    }

    fn query_end(&self) -> usize {
        self.fragment_start
            .map_or(self.text.len(), |start| start as usize)
    }

    fn path_end(&self) -> usize {
        self.query_start
            .map_or_else(|| self.query_end(), |start| start as usize)
    }
}

fn marked(mark: char, value: Option<&str>, set: &encode::Set) -> String {
    let mut text = String::new();
    if let Some(value) = value {
        text.push(mark);
        encode::push(&mut text, &parse::unbroken(value), set);
    }
    text
}

impl FromStr for Url {
    type Err = ParseError;

    fn from_str(input: &str) -> Result<Self, ParseError> {
        Self::parse(input)
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.text, f)
    }
}
