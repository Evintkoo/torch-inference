// Copyright (c) 2026 Torviello.
//! T-PRX-1 to 3 and the engine's half of T-SEC-3, with the real engine.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use serde_json::Value;

use crate::support::{
    Answer, FORM, PATIENCE, Serve, add_tiny_model, call, classify_body, folder, png,
};
#[cfg(unix)]
use crate::support::{broken_engine, command, free_port};

/// The value of the answer's header `name`.
fn header<'a>(answer: &'a Answer, name: &str) -> Option<&'a str> {
    let prefix = format!("{name}: ");
    let of = |line: &'a String| line.strip_prefix(&prefix);
    answer.headers.iter().find_map(of)
}

#[cfg(unix)]
#[test]
fn an_answer_that_would_let_another_page_read_it_is_filtered() {
    let (root, data) = folder();
    let program = broken_engine(root.path(), "none", &root.path().join("died"));
    let mut start = command(&data, free_port());
    start.arg("--engine").arg(program);
    let serve = Serve::spawn(start);
    serve.wait_for("running");
    let answer = serve.submit("/engine/classify", "application/json", b"{}");
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert!(
        answer
            .headers
            .iter()
            .any(|h| h.starts_with("x-request-id:")),
        "{:?}",
        answer.headers
    );
    let theirs = |h: &&String| h.starts_with("set-cookie") || h.starts_with("access-control-");
    assert_eq!(answer.headers.iter().find(theirs), None);
}

#[test]
fn only_listed_routes_pass() {
    let (_root, data) = folder();
    let serve = Serve::with_engine(&data);
    // Each of these answers 200 or 401 when it reaches the engine.
    for (method, path) in [
        ("GET", "/engine/health/live"),
        ("GET", "/engine/health"),
        ("GET", "/engine/models"),
        ("GET", "/engine/system"),
        ("GET", "/engine/metrics"),
        ("POST", "/engine/api/v1/models"),
        ("POST", "/engine/api/v1/classify"),
        ("GET", "/engine/classify"),
        ("PUT", "/engine/models/x/load"),
        ("POST", "/engine/models/%2e%2e/load"),
        ("POST", "/engine/models/x%2Fload"),
        ("POST", "/engine/api/v1/models/%252e%252e/load"),
        // Serve downloads the catalog's models only.
        ("POST", "/engine/models/nope/download"),
    ] {
        let answer = call(serve.port, method, path, &[], b"");
        assert_eq!(answer.status, 404, "{method} {path}: {}", answer.body);
        assert_eq!(answer.json()["code"], "not_found", "{method} {path}");
        assert_eq!(
            header(&answer, "x-request-id"),
            None,
            "{method} {path} reached the engine"
        );
    }
    let log = std::fs::read_to_string(data.join("serve.log")).unwrap();
    assert!(log.contains(r#""reason":"route""#), "{log}");
    for (method, path) in [
        ("POST", "/engine/classify"),
        ("POST", "/engine/detect"),
        ("DELETE", "/engine/models/nope/download"),
        ("POST", "/engine/models/nope/load"),
        ("POST", "/engine/models/nope/unload"),
        ("DELETE", "/engine/api/v1/models/nope"),
    ] {
        let answer = call(
            serve.port,
            method,
            path,
            &["content-type: application/json"],
            b"{}",
        );
        assert!(
            header(&answer, "x-request-id").is_some(),
            "{method} {path} did not reach the engine: {}",
            answer.body
        );
        assert!(
            ![401, 403].contains(&answer.status),
            "{method} {path}: {}",
            answer.body
        );
    }
}

#[test]
fn the_clients_credentials_are_replaced_by_serves_own() {
    let (_root, data) = folder();
    add_tiny_model(&data);
    let serve = Serve::with_engine(&data);
    serve.load_tiny();
    // The engine refuses this token, so an answer means that it never saw it.
    let body = classify_body("tiny", &png(16, 0));
    let kind = format!("content-type: {FORM}");
    let headers = [
        kind.as_str(),
        "authorization: Bearer client-secret",
        "cookie: session=client-secret",
    ];
    let answer = call(serve.port, "POST", "/engine/classify", &headers, &body);
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(header(&answer, "x-model-id"), Some("tiny"));
    assert!(
        answer
            .headers
            .iter()
            .all(|h| !h.starts_with("access-control-") && !h.contains("client-secret"))
    );
    let logs = serve.fetch("/api/logs?level=debug").to_string();
    assert!(!logs.contains("client-secret"), "{logs}");
}

#[test]
fn a_twenty_megabyte_photo_passes() {
    let (_root, data) = folder();
    add_tiny_model(&data);
    let serve = Serve::with_engine(&data);
    serve.load_tiny();
    let body = classify_body("tiny", &png(16, 20_000_000));
    assert!(body.len() > 20_000_000);
    let answer = serve.submit("/engine/classify", FORM, &body);
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(
        answer.json()["data"][0]["predictions"]
            .as_array()
            .map(Vec::len),
        Some(3),
        "{}",
        answer.body
    );
}

#[test]
fn the_engines_status_and_problem_body_arrive_unchanged() {
    let (_root, data) = folder();
    let serve = Serve::with_engine(&data);
    let answer = call(serve.port, "POST", "/engine/models/nope/load", &[], b"");
    assert_eq!(answer.status, 404);
    assert_eq!(
        header(&answer, "content-type"),
        Some("application/problem+json")
    );
    assert_eq!(
        header(&answer, "cache-control"),
        Some("no-store"),
        "the engine's own header"
    );
    assert_eq!(
        header(&answer, "content-length"),
        Some(answer.body.len().to_string().as_str())
    );
    let problem: Value = answer.json();
    assert_eq!(problem["code"], "model.not_found", "{problem}");
    assert_eq!(problem["status"], 404);
    let answer = serve.submit("/engine/classify", "application/json", b"{}");
    assert_eq!(answer.status, 415, "{}", answer.body);
    assert_eq!(answer.json()["code"], "unsupported_media_type");
    assert!(header(&answer, "x-request-id").is_some());
}

/// The engine hangs up on a body that is too large while it is still being sent,
/// and its refusal is lost on the way. Serve holds the same limit itself.
#[test]
fn a_body_larger_than_the_engine_takes_is_refused_as_too_large() {
    let (_root, data) = folder();
    let serve = Serve::with_engine(&data);
    let large = vec![b' '; 40 << 20];
    for _ in 0..3 {
        let answer = serve.submit("/engine/classify", FORM, &large);
        assert_eq!(answer.status, 413, "{}", answer.body);
        assert_eq!(answer.json()["code"], "payload_too_large");
    }
    // Without a declared length the size is known only as it arrives.
    let mut chunked = Vec::new();
    for part in large.chunks(1 << 20) {
        chunked.extend(format!("{:x}\r\n", part.len()).as_bytes());
        chunked.extend(part);
        chunked.extend(b"\r\n");
    }
    chunked.extend(b"0\r\n\r\n");
    let length = format!("content-length: {}", large.len());
    for (framing, body) in [
        (length.as_str(), &large),
        ("transfer-encoding: chunked", &chunked),
    ] {
        let mut stream = TcpStream::connect(("127.0.0.1", serve.port)).unwrap();
        stream.set_read_timeout(Some(PATIENCE)).unwrap();
        let head = format!(
            "POST /engine/classify HTTP/1.1\r\nhost: localhost:{}\r\nconnection: close\r\n\
             content-type: {FORM}\r\n{framing}\r\n\r\n",
            serve.port
        );
        stream.write_all(head.as_bytes()).unwrap();
        // Hanging up on a caller that still sends can lose the answer, as
        // Windows does, so the whole body has to be taken.
        stream.write_all(body).expect(framing);
        let mut answer = [0; 12];
        stream.read_exact(&mut answer).expect(framing);
        assert_eq!(&answer, b"HTTP/1.1 413", "{framing}");
    }
}

#[test]
fn what_passes_through_is_shown_in_requests_activity_and_logs() {
    let (_root, data) = folder();
    add_tiny_model(&data);
    let serve = Serve::with_engine(&data);
    serve.load_tiny();
    let good = serve.classify_tiny();
    assert_eq!(good.status, 200, "{}", good.body);
    let bad = serve.submit(
        "/engine/detect",
        "application/json",
        &classify_body("tiny", b"private-content"),
    );
    assert!(bad.status >= 400, "{}", bad.body);
    let answer = serve.fetch("/api/requests");
    let requests = answer["requests"].as_array().unwrap();
    assert_eq!(requests.len(), 2, "{answer}");
    assert_eq!(answer["next"], 2);
    let (first, second) = (&requests[0], &requests[1]);
    assert_eq!(
        (&first["seq"], &first["model"], &first["task"]),
        (&1.into(), &"tiny".into(), &"classification".into())
    );
    assert_eq!(first["error"], Value::Null);
    assert_eq!(first["request_id"].as_str(), header(&good, "x-request-id"));
    assert!(
        first["ms"].as_f64().unwrap() > 0.0 && first["at"].as_u64().unwrap() > 1_700_000_000_000
    );
    assert_eq!(second["task"], "detection");
    assert_eq!(second["error"], bad.json()["detail"]);
    assert!(!answer.to_string().contains("private-content"), "{answer}");
    assert_eq!(
        serve.fetch("/api/requests?after=1&limit=200")["requests"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );
    let activity = serve.fetch("/api/activity?minutes=60");
    let points = activity["points"].as_array().unwrap();
    assert_eq!(points.len(), 60);
    let last = &points[59];
    assert_eq!(last["errors"], 1, "{last}");
    assert!(last["rps"].as_f64().unwrap() > 0.0 && last["p50_ms"].as_f64().is_some());
    assert_eq!(points[0]["p50_ms"], Value::Null);
    assert_eq!(activity["models"][0]["id"], "tiny");
    assert!(activity["now"].as_u64().is_some());
    let filtered = serve.fetch("/api/activity?minutes=60&model=other");
    assert_eq!(filtered["points"][59]["errors"], 0);
    let logs = serve.fetch("/api/logs?model=tiny&level=info");
    let lines = logs["lines"].as_array().unwrap();
    assert!(!lines.is_empty(), "{logs}");
    for line in lines {
        assert_eq!(line["model"], "tiny");
        assert!(line["seq"].is_u64() && line["text"].is_string() && line["level"] != "debug");
    }
    let next = serve.fetch("/api/logs")["next"].as_u64().unwrap();
    assert_eq!(
        serve.fetch(&format!("/api/logs?after={next}"))["lines"]
            .as_array()
            .map(Vec::len),
        Some(0)
    );
}

/// Asked directly, without Serve's token, the engine answers its health check
/// and nothing else.
#[test]
fn the_engine_answers_only_its_health_check_without_the_token() {
    let (_root, data) = folder();
    let serve = Serve::with_engine(&data);
    let logs = serve.fetch("/api/logs");
    let port: u16 = logs["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|line| line["event"] == "listening")
        .find_map(|line| line["text"].as_str()?.split_once("port=")?.1.parse().ok())
        .unwrap_or_else(|| panic!("{logs}"));
    assert_eq!(call(port, "GET", "/health/live", &[], b"").status, 200);
    for (method, path) in [
        ("POST", "/classify"),
        ("GET", "/system"),
        ("GET", "/metrics"),
    ] {
        let answer = call(port, method, path, &[], b"");
        assert_eq!(answer.status, 401, "{method} {path}: {}", answer.body);
    }
}

/// Sends the head of a `classify` and the start of its body.
fn begin_upload(port: u16) -> TcpStream {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_read_timeout(Some(PATIENCE)).unwrap();
    let head = format!(
        "POST /engine/classify HTTP/1.1\r\nhost: localhost:{port}\r\ncontent-type: {FORM}\r\n\
         content-length: 1000\r\n\r\n--next-part"
    );
    stream.write_all(head.as_bytes()).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    stream
}

fn log_of(data: &std::path::Path) -> String {
    std::fs::read_to_string(data.join("serve.log")).unwrap()
}

#[test]
fn a_caller_that_gives_up_its_upload_is_not_a_failure_of_the_engine() {
    let (_root, data) = folder();
    let serve = Serve::with_engine(&data);
    let mut upload = begin_upload(serve.port);
    upload.shutdown(std::net::Shutdown::Write).unwrap();
    let _ = upload.read_to_end(&mut Vec::new());
    drop(upload);
    std::thread::sleep(Duration::from_millis(500));
    let requests = serve.fetch("/api/requests");
    assert_eq!(
        requests["requests"].as_array().map(Vec::len),
        Some(0),
        "{requests}"
    );
    assert!(
        !log_of(&data).contains("engine_call_failed"),
        "{}",
        log_of(&data)
    );
}

#[cfg(unix)]
#[test]
fn an_engine_that_breaks_off_a_call_is_answered_with_502_and_logged() {
    let (_root, data) = folder();
    let serve = Serve::with_engine(&data);
    let mut upload = begin_upload(serve.port);
    let started = log_of(&data);
    let line = started
        .lines()
        .find(|line| line.contains("engine_started"))
        .unwrap();
    let line: Value = serde_json::from_str(line).unwrap();
    let pid = line["pid"].as_u64().unwrap().to_string();
    let killed = std::process::Command::new("kill")
        .args(["-KILL", &pid])
        .status()
        .unwrap();
    assert!(killed.success());
    let mut answer = [0; 12];
    upload.read_exact(&mut answer).unwrap();
    assert_eq!(&answer, b"HTTP/1.1 502");
    let log = log_of(&data);
    let line = log
        .lines()
        .find(|line| line.contains(r#""event":"engine_call_failed""#))
        .unwrap_or_else(|| panic!("{log}"));
    assert!(
        line.contains(r#""route":"classify""#) && line.contains(r#""reason":"#),
        "{line}"
    );
    assert!(!log.contains("next-part"), "no content");
}
