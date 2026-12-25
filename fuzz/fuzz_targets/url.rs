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

fuzz_target!(|input: &str| {
    let mut lines = input.splitn(4, '\n');
    let Some(Ok(base)) = lines.next().map(Url::parse) else {
        return;
    };
    check(&base);
    let Some(Ok(mut url)) = lines.next().map(|reference| base.join(reference)) else {
        return;
    };
    check(&url);
    if let Some(username) = lines.next() {
        let before = url.clone();
        if url.set_username(username) {
            check(&url);
        } else {
            assert_eq!(url, before);
        }
    }
    if let Some(password) = lines.next() {
        let before = url.clone();
        if url.set_password(Some(password)) {
            check(&url);
        } else {
            assert_eq!(url, before);
        }
    }
});
