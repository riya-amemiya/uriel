use std::fmt::Write;
use std::hint::black_box;
use std::time::Instant;

const ROUNDS: usize = 5;
const CALLS: u32 = 20_000;

const BASE: &str = "https://example.com/a/b/c?x#y";
const FULL: &str = "https://user:pass@example.com:8443/a/b?x=1#f";

const PARSE: [(&str, &str); 12] = [
    ("short", "https://example.com/"),
    (
        "port, path, query, fragment",
        "https://www.example.com:8443/products/42/reviews?page=2&sort=new#latest",
    ),
    (
        "credentials and dot segments",
        "https://user:secret@example.com/a/./b/../c/d/../e?q=1",
    ),
    (
        "uppercase scheme and host",
        "HTTPS://WWW.EXAMPLE.COM/Path/To/File.HTML",
    ),
    ("IPv4 host", "http://192.168.10.254:8080/status"),
    ("IPv6 host", "http://[2001:db8::8a2e:370:7334]:8080/status"),
    (
        "percent-encoded path and query",
        "https://example.com/%E6%97%A5%E6%9C%AC/%E8%AA%9E?q=%E3%81%82%20b",
    ),
    (
        "path and query that need encoding",
        "https://example.com/a b/<c>/\u{65e5}\u{672c}?q=\u{3042} \"d\"",
    ),
    (
        "Latin host outside ASCII",
        "https://b\u{fc}cher.example/shop",
    ),
    ("Punycode host", "https://xn--bcher-kva.example/shop"),
    (
        "Japanese host",
        "https://\u{65e5}\u{672c}\u{8a9e}.example/shop",
    ),
    (
        "Arabic host",
        "https://\u{645}\u{62b}\u{627}\u{644}.example/shop",
    ),
];

const JOIN: [(&str, &str); 6] = [
    ("relative path", "../d/e?z"),
    ("absolute path", "/login?next=%2Fhome"),
    ("another host", "//cdn.example.net/app.js"),
    ("absolute URL", "https://other.example/x/y?z"),
    ("query only", "?page=2"),
    ("fragment only", "#top"),
];

fn time(call: &mut dyn FnMut()) -> f64 {
    let start = Instant::now();
    for _ in 0..CALLS {
        call();
    }
    start.elapsed().as_secs_f64() * 1e9 / f64::from(CALLS)
}

fn compare(name: &str, mut theirs: impl FnMut(), mut ours: impl FnMut()) {
    let (url, own) = (0..ROUNDS).fold((f64::MAX, f64::MAX), |(url, own), _| {
        (url.min(time(&mut theirs)), own.min(time(&mut ours)))
    });
    println!("| {name} | {own:.1} | {url:.1} |");
}

fn long() -> String {
    (0..40).fold(String::from("https://example.com/"), |mut text, i| {
        let _ = write!(text, "segment-{i}/");
        text
    }) + "?"
        + &(0..60).fold(String::new(), |mut text, i| {
            let _ = write!(text, "key{i}=value{i}&");
            text
        })
}

fn main() {
    println!("| Nanoseconds of one call | uriel | url |");
    println!("| --- | ---: | ---: |");

    let long = long();
    for (name, input) in PARSE
        .into_iter()
        .chain([("1.5 KB of path and query", long.as_str())])
    {
        compare(
            &format!("parse, {name}"),
            || {
                let _ = black_box(url::Url::parse(black_box(input)));
            },
            || {
                let _ = black_box(uriel::Url::parse(black_box(input)));
            },
        );
    }

    let theirs = url::Url::parse(BASE).expect("the base parses");
    let ours = uriel::Url::parse(BASE).expect("the base parses");
    for (name, input) in JOIN {
        compare(
            &format!("join, {name}"),
            || {
                let _ = black_box(black_box(&theirs).join(black_box(input)));
            },
            || {
                let _ = black_box(black_box(&ours).join(black_box(input)));
            },
        );
    }

    let theirs = url::Url::parse(FULL).expect("the URL parses");
    let ours = uriel::Url::parse(FULL).expect("the URL parses");
    compare(
        "every accessor once",
        || {
            let url = black_box(&theirs);
            black_box((
                url.scheme(),
                url.username(),
                url.password(),
                url.host_str(),
                url.port_or_known_default(),
                url.path(),
                url.query(),
                url.fragment(),
            ));
        },
        || {
            let url = black_box(&ours);
            black_box((
                url.scheme(),
                url.username(),
                url.password(),
                url.host_str(),
                url.port_or_known_default(),
                url.path(),
                url.query(),
                url.fragment(),
            ));
        },
    );
    compare(
        "clone and clear the credentials",
        || {
            let mut url = black_box(&theirs).clone();
            let _ = url.set_username("");
            let _ = url.set_password(None);
            black_box(url);
        },
        || {
            let mut url = black_box(&ours).clone();
            url.set_username("");
            url.set_password(None);
            black_box(url);
        },
    );
}
