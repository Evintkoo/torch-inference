// Copyright (c) 2026 Torviello.
//! What Serve says of the requests it passed on, and of the time it did not
//! see.

use serde_json::Value;

use crate::support::{FORM, Serve, add_tiny_model, classify_body, folder, kept, png};

#[test]
fn a_refused_request_is_listed_with_the_reason_and_not_the_title() {
    let (_root, data) = folder();
    add_tiny_model(&data);
    // A body limit of 1 MiB.
    drop(kept(&data));
    let serve = Serve::with_engine(&data);
    // Not loaded: the engine refuses it, and says why.
    let refused = serve.classify_tiny();
    assert!(refused.status >= 400, "{}", refused.body);
    let large = serve.submit(
        "/engine/classify",
        FORM,
        &classify_body("tiny", &png(16, 2 << 20)),
    );
    assert_eq!(large.status, 413, "{}", large.body);
    let requests = serve.fetch("/api/requests")["requests"].clone();
    for (request, answer) in [(&requests[0], refused), (&requests[1], large)] {
        let answer = answer.json();
        assert_ne!(answer["detail"], answer["title"]);
        assert_eq!(request["error"], answer["detail"], "{request}");
    }
}

#[test]
fn what_was_before_serve_started_is_not_known() {
    let (_root, data) = folder();
    let serve = Serve::with_engine(&data);
    let points = serve.fetch("/api/activity?minutes=60")["points"].clone();
    let (first, last) = (&points[0], &points[59]);
    assert_eq!(first["rps"], Value::Null, "{first}");
    assert_eq!(first["errors"], Value::Null, "{first}");
    assert_eq!(last["rps"], 0.0, "{last}");
    assert_eq!(last["errors"], 0, "{last}");
}
