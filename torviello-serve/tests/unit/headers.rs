// Copyright (c) 2026 Torviello.

use axum::http::{HeaderMap, HeaderName, HeaderValue};
use torviello_serve::infrastructure::proxy::{answer_headers, forwardable};

fn map(pairs: &[(&str, &str)]) -> HeaderMap {
    let mut headers = HeaderMap::new();
    for (name, value) in pairs {
        headers.append(
            HeaderName::from_bytes(name.as_bytes()).unwrap(),
            HeaderValue::from_str(value).unwrap(),
        );
    }
    headers
}

#[test]
fn credentials_host_hop_by_hop_and_forwarding_headers_stay_behind() {
    let dropped = [
        "authorization",
        "cookie",
        "host",
        "connection",
        "keep-alive",
        "proxy-authorization",
        "proxy-connection",
        "te",
        "trailer",
        "transfer-encoding",
        "upgrade",
        "expect",
        "forwarded",
        "x-forwarded-for",
        "x-forwarded-host",
        "x-forwarded-proto",
        "x-real-ip",
    ];
    let mut pairs: Vec<(&str, &str)> = dropped.iter().map(|name| (*name, "x")).collect();
    pairs.push(("connection", "x-private, close"));
    pairs.push(("x-private", "x"));
    pairs.extend([
        ("content-type", "application/json"),
        ("content-length", "7"),
        ("accept", "a"),
        ("accept", "b"),
    ]);
    let kept = forwardable(&map(&pairs));
    let mut names: Vec<&str> = kept.keys().map(HeaderName::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["accept", "content-length", "content-type"]);
    assert_eq!(kept.get_all("accept").iter().count(), 2);
}

#[test]
fn an_answer_keeps_no_cookie_cors_or_connection_header() {
    let kept = answer_headers(&map(&[
        ("set-cookie", "a=b"),
        ("access-control-allow-origin", "*"),
        ("access-control-expose-headers", "x-model-id"),
        ("connection", "x-private"),
        ("x-private", "x"),
        ("transfer-encoding", "chunked"),
        ("content-type", "application/json"),
        ("x-request-id", "1"),
    ]));
    let mut names: Vec<&str> = kept.keys().map(HeaderName::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["content-type", "x-request-id"]);
}
