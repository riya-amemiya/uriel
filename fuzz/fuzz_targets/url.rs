#![no_main]

use libfuzzer_sys::fuzz_target;
use uriel::{Host, Url};

fn check(url: &Url) {
    let text = url.as_str();
    assert!(text.is_ascii());
    assert_eq!(Url::parse(text).as_ref(), Ok(url));

    let mut tail = url.path().to_owned();
    if let Some(query) = url.query() {
        tail = tail + "?" + query;
    }
    if let Some(fragment) = url.fragment() {
        tail = tail + "#" + fragment;
    }
    assert!(text.ends_with(&tail));
    assert_eq!(text.as_bytes()[url.scheme().len()], b':');

    let host = url.host_str();
    match url.host() {
        None => assert_eq!(host, None),
        Some(Host::Domain(domain)) => assert_eq!(host, Some(domain)),
        Some(Host::Ipv4(address)) => assert_eq!(host, Some(address.to_string().as_str())),
        Some(Host::Ipv6(address)) => assert_eq!(
            host.and_then(|host| host.strip_prefix('[')?.strip_suffix(']')?.parse().ok()),
            Some(address)
        ),
    }
}

fn change(url: &mut Url, set: impl FnOnce(&mut Url) -> bool) {
    let before = url.clone();
    if set(url) {
        check(url);
    } else {
        assert_eq!(*url, before);
    }
}

fuzz_target!(|input: &str| {
    let mut lines = input.splitn(10, '\n');
    let Some(Ok(base)) = lines.next().map(Url::parse) else {
        return;
    };
    check(&base);
    let Some(Ok(mut url)) = lines.next().map(|reference| base.join(reference)) else {
        return;
    };
    check(&url);
    if let Some(username) = lines.next() {
        change(&mut url, |url| url.set_username(username));
    }
    if let Some(password) = lines.next() {
        change(&mut url, |url| url.set_password(Some(password)));
    }
    if let Some(host) = lines.next() {
        change(&mut url, |url| url.set_host(host));
    }
    if let Some(port) = lines.next() {
        change(&mut url, |url| url.set_port(port.parse().ok()));
    }
    if let Some(path) = lines.next() {
        change(&mut url, |url| url.set_path(path));
    }
    if let Some(query) = lines.next() {
        change(&mut url, |url| url.set_query(Some(query)));
    }
    if let Some(fragment) = lines.next() {
        change(&mut url, |url| url.set_fragment(Some(fragment)));
    }
    if let Some(scheme) = lines.next() {
        let before = url.clone();
        if !url.set_scheme(scheme) {
            assert_eq!(url, before);
        } else if url.scheme() == "file" {
            assert!(url.as_str().is_ascii());
            assert!(Url::parse(url.as_str()).is_ok());
        } else {
            check(&url);
        }
    }
});
