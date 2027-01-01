// Copyright (c) 2026 Torviello.
//! FR-9: with the network off, everything except downloading works. Every way
//! out leads to a listener that refuses and keeps what it was asked; the engine
//! is Serve's child and inherits it.

use std::time::{Duration, Instant};

use serde_json::Value;
use torviello_serve::domain::catalog::Catalog;

use crate::fixtures::{dead_end, passed_catalog};
use crate::support::{
    PATIENCE, Serve, add_tiny_model, call, command, engine_program, folder, free_port,
};
use crate::uploads::Form;

#[test]
fn with_no_way_out_only_a_download_is_missed() {
    let (_root, data) = folder();
    add_tiny_model(&data);
    let (way_out, heard) = dead_end();
    let (file, text) = passed_catalog(data.parent().unwrap());
    let mut start = command(&data, free_port());
    start.arg("--engine").arg(engine_program());
    start.arg("--catalog").arg(file);
    for name in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY"] {
        start.env(name, format!("http://127.0.0.1:{way_out}"));
    }
    start.env_remove("NO_PROXY").env_remove("no_proxy");
    let serve = Serve::spawn(start);
    serve.wait_for("running");

    for path in [
        "/",
        "/api/models",
        "/api/settings",
        "/api/logs",
        "/api/requests",
    ] {
        assert_eq!(
            call(serve.port, "GET", path, &[], b"").status,
            200,
            "{path}"
        );
    }
    serve.load_tiny();
    assert_eq!(serve.classify_tiny().status, 200);
    let added = Form::tiny("own").send(&serve);
    assert_eq!(added.status, 201, "{}", added.body);
    let gone = call(serve.port, "DELETE", "/engine/api/v1/models/own", &[], b"");
    assert!(gone.status < 300, "{}: {}", gone.status, gone.body);
    let restart = call(serve.port, "POST", "/api/engine/restart", &[], b"");
    assert_eq!(restart.status, 202, "{}", restart.body);
    serve.wait_for("running");
    assert_eq!(*heard.lock().unwrap(), [""; 0], "something was sent out");

    // The one thing that needs the network is missed, so the listener hears.
    let id = &Catalog::parse(&text).unwrap().models[0].id;
    let path = format!("/engine/models/{id}/download");
    assert_eq!(call(serve.port, "POST", &path, &[], b"").status, 202);
    let since = Instant::now();
    loop {
        let list = serve.fetch("/api/models");
        let all: &Vec<Value> = list["models"].as_array().unwrap();
        if all.iter().any(|m| m["id"] == *id && m["state"] == "failed") {
            break;
        }
        assert!(since.elapsed() < PATIENCE, "{list}");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!heard.lock().unwrap().is_empty());
}
