// Copyright (c) 2026 Torviello.

use torviello_serve::domain::origin::{Fetch, Refused, allowed, fetched};

const PORT: u16 = 8421;

#[test]
fn both_own_names_are_allowed_with_and_without_an_origin() {
    for host in ["127.0.0.1:8421", "localhost:8421"] {
        for origin in [
            None,
            Some("http://127.0.0.1:8421"),
            Some("http://localhost:8421"),
        ] {
            assert_eq!(
                allowed(Some(host), origin, PORT),
                Ok(()),
                "{host} {origin:?}"
            );
        }
    }
}

#[test]
fn any_other_host_is_refused() {
    let hosts = [
        "",
        "evil.test",
        "evil.test:8421",
        "127.0.0.1",
        "localhost",
        "127.0.0.1:8422",
        "127.0.0.1:08421",
        "127.0.0.1:8421.",
        "localhost.:8421",
        "LOCALHOST:8421",
        "Localhost:8421",
        "[::1]:8421",
        "[::ffff:127.0.0.1]:8421",
        "0.0.0.0:8421",
        "127.1:8421",
        "2130706433:8421",
        "user@127.0.0.1:8421",
        "127.0.0.1:8421@evil.test",
        "localhost:8421.evil.test",
        "localhost.evil.test:8421",
        " localhost:8421",
        "localhost:8421 ",
        "localhost:8421, evil.test",
        "http://localhost:8421",
    ];
    for host in hosts {
        assert_eq!(
            allowed(Some(host), None, PORT),
            Err(Refused::Host),
            "{host:?}"
        );
    }
    assert_eq!(allowed(None, None, PORT), Err(Refused::Host));
}

#[test]
fn any_other_origin_is_refused() {
    let origins = [
        "",
        "null",
        "http://evil.test",
        "http://evil.test:8421",
        "https://127.0.0.1:8421",
        "http://127.0.0.1",
        "http://localhost",
        "http://127.0.0.1:8422",
        "http://127.0.0.1:8421/",
        "http://127.0.0.1:8421.",
        "http://localhost.:8421",
        "HTTP://localhost:8421",
        "http://LocalHost:8421",
        "http://[::1]:8421",
        "http://user@localhost:8421",
        "http://localhost:8421@evil.test",
        "http://localhost:8421.evil.test",
        "http://localhost:8421 http://evil.test",
        "localhost:8421",
        "file://",
    ];
    for origin in origins {
        let answer = allowed(Some("127.0.0.1:8421"), Some(origin), PORT);
        assert_eq!(answer, Err(Refused::Origin), "{origin:?}");
    }
}

#[test]
fn where_a_browser_says_a_request_came_from_decides_it() {
    let (nav, doc) = (Some("navigate"), Some("document"));
    let cases = [
        // method, path, site, mode, dest, passes
        ("GET", "/api/models", None, None, None, true),
        ("POST", "/engine/classify", None, None, None, true),
        ("GET", "/api/models", Some("same-origin"), None, None, true),
        (
            "DELETE",
            "/engine/api/v1/models/x",
            Some("same-origin"),
            None,
            None,
            true,
        ),
        ("GET", "/api/settings", Some("none"), nav, doc, true),
        ("GET", "/", Some("cross-site"), nav, doc, true),
        ("GET", "/models", Some("same-site"), nav, doc, true),
        // A name that only begins like the calls is a file of the page.
        ("GET", "/apis", Some("cross-site"), nav, doc, true),
        ("GET", "/api/models", Some("cross-site"), nav, doc, false),
        ("GET", "/api", Some("cross-site"), nav, doc, false),
        ("GET", "/engine/models", Some("same-site"), nav, doc, false),
        (
            "GET",
            "/api/models",
            Some("cross-site"),
            Some("no-cors"),
            Some("image"),
            false,
        ),
        ("GET", "/api/models", Some("same-site"), None, None, false),
        ("GET", "/", Some("cross-site"), nav, Some("iframe"), false),
        ("GET", "/", Some("cross-site"), Some("no-cors"), doc, false),
        ("GET", "/", Some("cross-site"), nav, None, false),
        ("GET", "/", Some("cross-site"), None, doc, false),
        ("HEAD", "/", Some("cross-site"), nav, doc, false),
        ("POST", "/", Some("cross-site"), nav, doc, false),
        ("GET", "/", Some("Same-Origin"), None, None, false),
        ("GET", "/", Some("elsewhere"), None, None, false),
        ("GET", "/", Some(""), nav, doc, false),
        ("GET", "/", Some("same-origin"), Some(""), None, false),
        ("GET", "/", Some("same-origin"), None, Some(""), false),
    ];
    for (method, path, site, mode, dest, passes) in cases {
        let expected = if passes { Ok(()) } else { Err(Refused::Origin) };
        let fetch = Fetch { site, mode, dest };
        assert_eq!(
            fetched(method, path, fetch),
            expected,
            "{method} {path} {fetch:?}"
        );
    }
}
