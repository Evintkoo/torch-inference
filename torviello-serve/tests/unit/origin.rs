// Copyright (c) 2026 Torviello.

use torviello_serve::domain::origin::{Refused, allowed};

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
