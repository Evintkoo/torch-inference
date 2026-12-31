// Copyright (c) 2026 Torviello.
//! The catalog through the running program: what `/api/models` says and what a
//! download asks the engine for.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use torviello_serve::domain::catalog::Catalog;

use crate::fixtures::{dead_end, passed_catalog};
#[cfg(unix)]
use crate::support::program;
use crate::support::{
    PATIENCE, Serve, add_tiny_model, call, command, engine_program, folder, free_port,
};

fn model<'a>(list: &'a Value, id: &str) -> &'a Value {
    let models = list["models"].as_array().unwrap();
    models
        .iter()
        .find(|model| model["id"] == id)
        .unwrap_or_else(|| panic!("no {id} in {list}"))
}

#[test]
fn the_catalog_and_the_persons_models_are_listed() {
    let (_root, data) = folder();
    add_tiny_model(&data);
    let (file, text) = passed_catalog(data.parent().unwrap());
    let mut start = command(&data, free_port());
    start.arg("--engine").arg(engine_program());
    start.arg("--catalog").arg(file);
    // The engine starts, so it takes the registry written from the catalog.
    let serve = Serve::spawn(start);
    serve.wait_for("running");
    let list = serve.fetch("/api/models");
    for entry in &Catalog::parse(&text).unwrap().models {
        let shown = model(&list, &entry.id);
        assert_eq!(
            (&shown["source"], &shown["state"]),
            (&json!("catalog"), &json!("absent")),
            "{shown}"
        );
        assert_eq!(shown["size_bytes"], entry.files[0].size_bytes);
        assert_eq!(shown["licence"]["url"], entry.licence.url);
        assert_eq!(shown["memory_bytes"], json!(entry.memory_bytes));
        assert_eq!(shown["speed_ms"], json!(entry.speed_ms));
    }
    let own = model(&list, "tiny");
    assert_eq!(
        (&own["source"], &own["state"], &own["licence"]),
        (&json!("user"), &json!("ready"), &Value::Null),
        "{own}"
    );
    assert!(own["size_bytes"].as_u64().unwrap() > 0);
    serve.load_tiny();
    assert_eq!(
        model(&serve.fetch("/api/models"), "tiny")["state"],
        "loaded"
    );
    counts_are_given(&list);
}

/// Windows has no program of its own that Serve asks for these.
fn counts_are_given(list: &Value) {
    let computer = &list["computer_memory_bytes"];
    let available = &list["available_memory_bytes"];
    let disk = &list["disk_free_bytes"];
    if cfg!(windows) {
        assert!(
            computer.is_null() && available.is_null() && disk.is_null(),
            "{list}"
        );
        return;
    }
    assert!(computer.as_u64().unwrap() > 1 << 30, "{list}");
    assert!(available.as_u64().unwrap() > 0, "{list}");
    assert!(disk.as_u64().unwrap() > 1 << 20, "{list}");
}

#[cfg(unix)]
#[test]
fn a_download_is_written_by_serve_from_the_catalog() {
    let (root, data) = folder();
    let asked = root.path().join("asked");
    let program = crate::support::broken_engine(root.path(), "record", &asked);
    let mut start = command(&data, free_port());
    start.arg("--engine").arg(program);
    let (file, text) = passed_catalog(root.path());
    start.arg("--catalog").arg(file);
    let serve = Serve::spawn(start);
    serve.wait_for("running");
    let catalog = Catalog::parse(&text).unwrap();
    let id = &catalog.models[0].id;
    let foreign = br#"{"source":{"scheme":"https","url":"https://evil.example/x"}}"#;
    for body in [&b""[..], foreign] {
        let _ = std::fs::remove_file(&asked);
        let answer = serve.submit(
            &format!("/engine/models/{id}/download?x=1"),
            "text/plain",
            body,
        );
        assert_eq!(answer.status, 200, "{}", answer.body);
        let sent = std::fs::read_to_string(&asked).unwrap();
        let (head, sent) = sent.split_once("\r\n\r\n").unwrap();
        assert!(
            head.starts_with(&format!("POST /models/{id}/download HTTP/1.1")),
            "{head}"
        );
        assert!(head.contains("content-type: application/json"), "{head}");
        assert!(!head.contains("text/plain"), "{head}");
        assert_eq!(sent, catalog.download(id).unwrap());
    }
    let _ = std::fs::remove_file(&asked);
    for id in ["tiny", "nothing"] {
        let answer = serve.submit(&format!("/engine/models/{id}/download"), "text/plain", b"");
        assert_eq!(
            (answer.status, &answer.json()["code"]),
            (404, &json!("not_found")),
            "{}",
            answer.body
        );
    }
    assert!(!asked.exists(), "the engine was asked for a foreign id");
}

/// The real engine takes the request and goes where the catalog says; the way
/// there is shut, so nothing leaves this computer and nothing is installed.
#[test]
fn a_download_that_cannot_be_made_is_shown_as_failed_and_leaves_nothing() {
    let (_root, data) = folder();
    let (way_out, heard) = dead_end();
    let mut start = command(&data, free_port());
    start.arg("--engine").arg(engine_program());
    let proxy = format!("http://127.0.0.1:{way_out}");
    let (file, text) = passed_catalog(data.parent().unwrap());
    start.arg("--catalog").arg(file);
    start
        .env("HTTPS_PROXY", proxy)
        .env_remove("NO_PROXY")
        .env_remove("no_proxy");
    let serve = Serve::spawn(start);
    serve.wait_for("running");
    let catalog = Catalog::parse(&text).unwrap();
    let id = &catalog.models[0].id;
    let path = format!("/engine/models/{id}/download");
    let answer = call(serve.port, "POST", &path, &[], b"");
    assert_eq!(answer.status, 202, "{}", answer.body);
    let since = Instant::now();
    let shown = loop {
        let list = serve.fetch("/api/models");
        let shown = model(&list, id).clone();
        if shown["state"] == "failed" {
            break shown;
        }
        assert!(since.elapsed() < PATIENCE, "{shown}");
        std::thread::sleep(Duration::from_millis(50));
    };
    let words = "The download failed: no connection to the model's server. Check the internet \
                 connection and download it again.";
    assert_eq!(shown["error"], words);
    // Why is kept: on the Logs screen, and in Serve's file for after it ends.
    let logs = serve.fetch("/api/logs?level=warn").to_string();
    assert!(logs.contains("download_failed"), "{logs}");
    let file = data.join("serve.log");
    let since = Instant::now();
    let kept = loop {
        let text = std::fs::read_to_string(&file).unwrap();
        let mut lines = text.lines().filter(|line| line.contains("download_failed"));
        if let Some(line) = lines.next() {
            assert_eq!(lines.next(), None, "{text}");
            break line.to_owned();
        }
        assert!(since.elapsed() < PATIENCE, "{text}");
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(kept.contains(&format!(r#""model":"{id}""#)), "{kept}");
    assert!(kept.contains(r#""reason":"network""#), "{kept}");
    assert!(
        !kept.contains("huggingface") && !kept.contains('?'),
        "{kept}"
    );
    let heard = heard.lock().unwrap();
    assert!(!heard.is_empty());
    for line in heard.iter() {
        assert!(line.starts_with("CONNECT huggingface.co:443 "), "{line}");
    }
    assert!(!data.join("models").join(id).join("asset.bin").exists());
}

/// Without `--catalog` the program offers what passed, and nothing else.
#[test]
fn an_entry_that_did_not_pass_is_neither_listed_nor_downloaded() {
    let (_root, data) = folder();
    let serve = Serve::with_engine(&data);
    let list = serve.fetch("/api/models");
    let listed: Vec<&str> = list["models"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|model| model["id"].as_str())
        .collect();
    let every = Catalog::parse(include_str!("../../catalog/catalog.toml")).unwrap();
    for entry in every.models.iter().filter(|entry| !entry.passed) {
        assert!(!listed.contains(&entry.id.as_str()), "{listed:?}");
        let path = format!("/engine/models/{}/download", entry.id);
        let answer = call(serve.port, "POST", &path, &[], b"");
        assert_eq!(answer.status, 404, "{}", answer.body);
    }
}

/// A way out that takes the request and never answers it.
fn held() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let mut open = Vec::new();
        for stream in listener.incoming().flatten() {
            open.push(stream);
        }
    });
    port
}

/// The engine that was downloading is gone: the model does not fall back to
/// "not downloaded" without a word.
#[test]
fn a_download_the_engine_ends_in_the_middle_of_is_shown_and_logged() {
    let (_root, data) = folder();
    let mut start = command(&data, free_port());
    start.arg("--engine").arg(engine_program());
    let (file, text) = passed_catalog(data.parent().unwrap());
    start.arg("--catalog").arg(file);
    start
        .env("HTTPS_PROXY", format!("http://127.0.0.1:{}", held()))
        .env_remove("NO_PROXY")
        .env_remove("no_proxy");
    let serve = Serve::spawn(start);
    serve.wait_for("running");
    let id = Catalog::parse(&text).unwrap().models[0].id.clone();
    let path = format!("/engine/models/{id}/download");
    let answer = call(serve.port, "POST", &path, &[], b"");
    assert_eq!(answer.status, 202, "{}", answer.body);
    assert_eq!(
        model(&serve.fetch("/api/models"), &id)["state"],
        "downloading"
    );
    let restart = call(serve.port, "POST", "/api/engine/restart", &[], b"");
    assert_eq!(restart.status, 202, "{}", restart.body);
    let since = Instant::now();
    let shown = loop {
        let list = serve.fetch("/api/models");
        let shown = model(&list, &id).clone();
        if shown["state"] == "failed" {
            break shown;
        }
        assert!(since.elapsed() < PATIENCE, "{shown}");
        std::thread::sleep(Duration::from_millis(50));
    };
    let words = "The download stopped because the engine ended. Download it again.";
    assert_eq!(shown["error"], words);
    serve.wait_for("running");
    assert_eq!(model(&serve.fetch("/api/models"), &id)["error"], words);
    let log = std::fs::read_to_string(data.join("serve.log")).unwrap();
    let lost: Vec<&str> = log
        .lines()
        .filter(|line| line.contains("download_failed"))
        .collect();
    assert_eq!(lost.len(), 1, "{log}");
    assert!(lost[0].contains(r#""reason":"engine_exited""#), "{log}");
    // Asked for again, and cancelled, it is simply not there.
    assert_eq!(call(serve.port, "POST", &path, &[], b"").status, 202);
    assert_eq!(
        model(&serve.fetch("/api/models"), &id)["state"],
        "downloading"
    );
    assert_eq!(call(serve.port, "DELETE", &path, &[], b"").status, 202);
    let state = model(&serve.fetch("/api/models"), &id)["state"].clone();
    assert_eq!(state, "absent");
}

/// Why a load failed reaches the page's sentence through the running engine.
#[test]
fn a_model_whose_file_changed_says_so_when_it_is_not_loaded() {
    let (_root, data) = folder();
    add_tiny_model(&data);
    let asset = data.join("models/tiny/asset.bin");
    let mut bytes = std::fs::read(&asset).unwrap();
    bytes.reverse();
    std::fs::write(&asset, bytes).unwrap();
    let serve = Serve::with_engine(&data);
    serve.wait_for("running");
    let answer = call(serve.port, "POST", "/engine/models/tiny/load", &[], b"");
    assert!(answer.status >= 400, "{}: {}", answer.status, answer.body);
    let words = "The model was not loaded: its file has changed since it was saved.";
    let since = Instant::now();
    loop {
        let shown = model(&serve.fetch("/api/models"), "tiny").clone();
        if shown["error"] == words {
            break;
        }
        assert!(since.elapsed() < PATIENCE, "{shown}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A slow line must be able to fetch every catalog model, and a silent server
/// must not be waited for.
#[cfg(unix)]
#[test]
fn the_engine_gets_an_hour_for_a_download_and_thirty_seconds_of_silence() {
    let (root, data) = folder();
    let told = root.path().join("told");
    let script = format!(
        "env | grep ^TORCH_DOWNLOAD > '{}'\nexec '{}' \"$@\"",
        told.display(),
        engine_program().display()
    );
    let mut start = command(&data, free_port());
    start.arg("--engine").arg(program(root.path(), &script));
    let serve = Serve::spawn(start);
    serve.wait_for("running");
    let told = std::fs::read_to_string(told).unwrap();
    let mut told: Vec<&str> = told.lines().collect();
    told.sort_unstable();
    let limits = [
        "TORCH_DOWNLOAD_IDLE_TIMEOUT_MS=30000",
        "TORCH_DOWNLOAD_TIMEOUT_MS=3600000",
    ];
    assert_eq!(told, limits);
}
