// Copyright (c) 2026 Torviello.
//! Starting the engine, against programs that behave as a broken or a hostile
//! one would: a script stands where the engine is.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use torviello_serve::application::engine_process::{EngineProcess, Phase, Settings};
use torviello_serve::domain::health::HealthRule;
use torviello_serve::domain::history::History;
use torviello_serve::infrastructure::log::Log;

use crate::support::{PATIENCE, Serve, command, folder, free_port, kept, program};

fn serve_with(data: &Path, program: &Path) -> Serve {
    let mut start = command(data, free_port());
    start.arg("--engine").arg(program);
    Serve::spawn(start)
}

/// The content of a file a script writes, once it is there.
fn written(path: &Path) -> String {
    let asked = Instant::now();
    loop {
        match std::fs::read_to_string(path) {
            Ok(text) if text.ends_with('\n') => return text,
            _ => assert!(asked.elapsed() < PATIENCE, "no {}", path.display()),
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

async fn stopped(engine: &EngineProcess) {
    let asked = Instant::now();
    while engine.status().state != Phase::Stopped {
        assert!(
            asked.elapsed() < Duration::from_secs(10),
            "{:?}",
            engine.status()
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn an_engine_that_never_listens_is_given_up_after_one_restart() {
    let root = tempfile::tempdir().unwrap();
    let log = Arc::new(Log::open(root.path(), 1_000_000, false).unwrap());
    let engine = EngineProcess::start(Settings {
        program: program(root.path(), "exec cat > /dev/null"),
        data: root.path().to_path_buf(),
        kept: kept(root.path()),
        debug: false,
        start_limit: Duration::from_millis(500),
        health: HealthRule::default(),
        registry: "models = []".into(),
        log,
        history: Arc::new(History::default()),
    })
    .unwrap();
    // Counted by Serve: a script may be ended before it has run at all.
    let count = || {
        let log = std::fs::read_to_string(root.path().join("serve.log")).unwrap();
        log.matches(r#""event":"engine_started""#).count()
    };
    stopped(&engine).await;
    let reason = engine.status().reason.unwrap();
    assert!(reason.contains("ready"), "{reason}");
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(count(), 2);
    engine.restart();
    let asked = Instant::now();
    while count() < 3 {
        assert!(asked.elapsed() < Duration::from_secs(10));
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    stopped(&engine).await;
    assert_eq!(count(), 4);
    engine.stop().await;
    let log = std::fs::read_to_string(root.path().join("serve.log")).unwrap();
    assert!(log.contains(r#""reason":"not_ready""#), "{log}");
}

/// Answers whatever is asked, and keeps it.
fn stranger(listener: TcpListener) -> Arc<Mutex<String>> {
    let heard = Arc::new(Mutex::new(String::new()));
    let kept = Arc::clone(&heard);
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut request = [0; 4096];
            let read = stream.read(&mut request).unwrap_or(0);
            kept.lock()
                .unwrap()
                .push_str(&String::from_utf8_lossy(&request[..read]));
            let _ = stream
                .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}");
        }
    });
    heard
}

/// A program that holds the port the engine was to use: with a port chosen by
/// Serve it would be asked, and then be given the token. The second half names
/// its port where the engine does not report, on standard error.
#[test]
fn a_stranger_on_a_port_is_never_given_the_token() {
    let (root, data) = folder();
    let given = root.path().join("given");
    let theirs = root.path().join("theirs");
    let script = format!(
        "echo \"$TORCH_PORT\" > '{}'\n\
         while [ ! -f '{theirs}' ]; do sleep 0.05; done\n\
         printf '{{\"fields\":{{\"event\":\"listening\",\"port\":%s}}}}\\n' \"$(cat '{theirs}')\" >&2\n\
         exec cat > /dev/null",
        given.display(),
        theirs = theirs.display(),
    );
    let serve = serve_with(&data, &program(root.path(), &script));
    let port: u16 = written(&given).trim().parse().unwrap();
    let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
    let port_taken = listener.local_addr().unwrap().port();
    let heard = stranger(listener);
    std::fs::write(root.path().join("part"), format!("{port_taken}\n")).unwrap();
    std::fs::rename(root.path().join("part"), &theirs).unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(*heard.lock().unwrap(), "", "the stranger was asked");
    assert_eq!(port, 0, "Serve chose the port itself");
    assert_eq!(serve.fetch("/api/status")["engine"]["state"], "starting");
}

#[test]
fn what_a_caller_holds_for_another_engine_does_not_reach_the_child() {
    let (root, data) = folder();
    let env = root.path().join("env");
    let script = format!(
        "env > '{env}.part'\nmv '{env}.part' '{env}'\nexec cat > /dev/null",
        env = env.display()
    );
    let mut start = command(&data, free_port());
    start.arg("--engine").arg(program(root.path(), &script));
    start.env("TORCH_MODEL_VARIANT", "leaked-1");
    start.env("INFERENCE_TIMEOUT_MS", "leaked-2");
    start.env("TORCH_PORT", "leaked-3");
    let _serve = Serve::spawn(start);
    let seen = written(&env);
    assert!(seen.contains("TORCH_HOST=127.0.0.1"), "{seen}");
    assert!(!seen.contains("leaked"), "{seen}");
}

/// Waiting restarts are one, and the end comes before them.
#[test]
fn a_hundred_waiting_restarts_do_not_delay_the_end() {
    for how in ["INT", "TERM"] {
        let (root, data) = folder();
        // Takes a second to go once its input closes.
        let script = "cat > /dev/null\nsleep 1";
        let mut serve = serve_with(&data, &program(root.path(), script));
        for _ in 0..100 {
            let answer = serve.submit("/api/engine/restart", "application/json", b"");
            assert_eq!(answer.status, 202);
        }
        let asked = Instant::now();
        let sent = std::process::Command::new("kill")
            .arg(format!("-{how}"))
            .arg(serve.child.id().to_string())
            .status()
            .unwrap();
        assert!(sent.success());
        while serve.child.try_wait().unwrap().is_none() {
            assert!(asked.elapsed() < Duration::from_secs(5), "{how}");
            std::thread::sleep(Duration::from_millis(20));
        }
        let log = std::fs::read_to_string(data.join("serve.log")).unwrap();
        let starts = log.matches(r#""event":"engine_started""#).count();
        assert!(starts <= 3, "{starts} starts");
        let last = log
            .lines()
            .rfind(|line| line.contains(r#""event":"engine_started""#))
            .unwrap();
        let pid = serde_json::from_str::<serde_json::Value>(last).unwrap()["pid"].to_string();
        let shown = std::process::Command::new("ps")
            .args(["-o", "stat=", "-p", &pid])
            .output()
            .unwrap();
        let state = String::from_utf8_lossy(&shown.stdout);
        assert!(
            state.trim().is_empty() || state.trim().starts_with('Z'),
            "the engine still runs: {state}"
        );
    }
}

/// An engine of an earlier release ignores settings it does not know, and would
/// answer with other scores without saying so.
#[test]
fn an_engine_older_than_serve_is_not_used() {
    let (root, data) = folder();
    let engine = crate::support::broken_engine(root.path(), "old", &root.path().join("no"));
    let serve = serve_with(&data, &engine);
    serve.wait_for("stopped");
    let status = serve.fetch("/api/status");
    let reason = status["engine"]["reason"].as_str().unwrap();
    assert!(reason.contains("older"), "{reason}");
    std::thread::sleep(Duration::from_millis(500));
    let log = std::fs::read_to_string(data.join("serve.log")).unwrap();
    let starts = log.matches(r#""event":"engine_started""#).count();
    assert_eq!(starts, 1, "it is not started again: {log}");
    assert!(log.contains(r#""reason":"too_old""#), "{log}");
}

#[test]
fn an_engine_that_says_no_version_is_not_used() {
    let (root, data) = folder();
    let engine = crate::support::broken_engine(root.path(), "nameless", &root.path().join("no"));
    let serve = serve_with(&data, &engine);
    serve.wait_for("stopped");
    let status = serve.fetch("/api/status");
    let reason = status["engine"]["reason"].as_str().unwrap();
    assert!(reason.contains("version"), "{reason}");
    let log = std::fs::read_to_string(data.join("serve.log")).unwrap();
    assert!(log.contains(r#""reason":"no_version""#), "{log}");
}

/// Late is not old: an engine that takes longer over its version than over a
/// liveness check is waited for.
#[test]
fn an_engine_that_says_its_version_late_is_used() {
    let (root, data) = folder();
    let engine = crate::support::broken_engine(root.path(), "late", &root.path().join("no"));
    let serve = serve_with(&data, &engine);
    serve.wait_for("running");
}

#[tokio::test]
async fn an_engine_that_never_says_its_version_is_not_called_an_old_one() {
    let root = tempfile::tempdir().unwrap();
    let log = Arc::new(Log::open(root.path(), 1_000_000, false).unwrap());
    let engine = EngineProcess::start(Settings {
        program: crate::support::broken_engine(root.path(), "busy", &root.path().join("no")),
        data: root.path().to_path_buf(),
        kept: kept(root.path()),
        debug: false,
        start_limit: Duration::from_secs(2),
        health: HealthRule::default(),
        registry: "models = []".into(),
        log,
        history: Arc::new(History::default()),
    })
    .unwrap();
    stopped(&engine).await;
    let reason = engine.status().reason.unwrap();
    assert!(!reason.contains("Download"), "{reason}");
    engine.stop().await;
    let log = std::fs::read_to_string(root.path().join("serve.log")).unwrap();
    assert!(!log.contains("no_version"), "{log}");
    let starts = log.matches(r#""event":"engine_started""#).count();
    assert_eq!(starts, 2, "started again, as one that is not ready: {log}");
}
