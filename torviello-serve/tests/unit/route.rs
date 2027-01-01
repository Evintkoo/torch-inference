// Copyright (c) 2026 Torviello.

use torviello_serve::domain::route::{Call, listed};

#[test]
fn every_listed_call_is_known_with_the_engines_path() {
    let inference = [
        ("/engine/classify", "/classify", Call::Classify),
        ("/engine/detect", "/detect", Call::Detect),
    ];
    for (path, engine, call) in inference {
        assert_eq!(listed("POST", path), Some((call, engine)), "{path}");
    }
    for (method, path) in [
        ("POST", "/engine/models/resnet-50/download"),
        ("DELETE", "/engine/models/resnet-50/download"),
        ("POST", "/engine/models/a.b_c-1/load"),
        ("POST", "/engine/models/A/unload"),
        ("DELETE", "/engine/api/v1/models/mine"),
    ] {
        let engine = path.strip_prefix("/engine").unwrap();
        assert_eq!(
            listed(method, path),
            Some((Call::Model, engine)),
            "{method} {path}"
        );
    }
}

#[test]
fn nothing_else_is_listed() {
    for method in ["GET", "HEAD", "PUT", "PATCH", "OPTIONS", "DELETE"] {
        assert_eq!(listed(method, "/engine/classify"), None, "{method}");
    }
    let long = format!("/engine/models/{}/load", "a".repeat(129));
    for path in [
        "/engine",
        "/engine/",
        "/classify",
        "/engine/classify/",
        "/engine//classify",
        "/engine/models",
        "/engine/api/v1/models",
        "/engine/system",
        "/engine/health",
        "/engine/infer",
        "/engine/models/x/status",
        "/engine/models//load",
        "/engine/models/./load",
        "/engine/models/../load",
        "/engine/models/.hidden/load",
        "/engine/models/%2e%2e/load",
        "/engine/models/a%2Fb/load",
        "/engine/models/a%252Fb/load",
        "/engine/models/a/b/load",
        "/engine/models/a%00/load",
        "/engine/models/é/load",
        "/engine/models/a;x/load",
        "/engine/%63lassify",
        "/engine/classify%2F..%2Fsystem",
        long.as_str(),
    ] {
        assert_eq!(listed("POST", path), None, "{path}");
    }
}
