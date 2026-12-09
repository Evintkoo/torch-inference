// Copyright (c) 2026 Torviello.
//! Which plain-http URLs `secure_url` accepts.

use super::secure_url;

#[test]
fn plain_http_is_accepted_only_for_loopback_hosts() {
    for loopback in [
        "http://localhost:8080/jwks",
        "http://127.0.0.1/jwks",
        "http://[::1]:9000/jwks",
    ] {
        assert!(secure_url(loopback), "{loopback}");
    }
    for remote in [
        "http://issuer.example/jwks",
        "http://10.0.0.5/jwks",
        "ftp://localhost/x",
    ] {
        assert!(!secure_url(remote), "{remote}");
    }
}
