// Copyright (c) 2026 Torviello.
//! `/api/models` while the engine does not answer: what is on disk and what was
//! last heard stays listed.

use serde_json::Value;

use crate::support::{Serve, add_tiny_model, command, folder, free_port};

fn tiny(serve: &Serve) -> Value {
    let list = serve.fetch("/api/models");
    let models = list["models"].as_array().unwrap();
    let found = models.iter().find(|model| model["id"] == "tiny");
    found.unwrap_or_else(|| panic!("no tiny in {list}")).clone()
}

fn shows_tiny_from_disk(serve: &Serve, engine: &str) {
    let shown = tiny(serve);
    assert_eq!(serve.fetch("/api/status")["engine"]["state"], engine);
    assert_eq!(
        (&shown["source"], &shown["state"], &shown["task"]),
        (&"user".into(), &"ready".into(), &"classification".into()),
        "{shown}"
    );
    assert!(shown["size_bytes"].as_u64().unwrap() > 0, "{shown}");
}

#[test]
fn a_persons_model_is_listed_while_the_engine_is_stopped() {
    let (_root, data) = folder();
    add_tiny_model(&data);
    let mut start = command(&data, free_port());
    start.arg("--engine").arg(data.join("no-engine"));
    shows_tiny_from_disk(&Serve::spawn(start), "stopped");
}

#[cfg(unix)]
#[test]
fn a_persons_model_is_listed_while_the_engine_starts() {
    let (root, data) = folder();
    add_tiny_model(&data);
    let mut start = command(&data, free_port());
    let never = crate::support::program(root.path(), "exec cat > /dev/null");
    start.arg("--engine").arg(never);
    shows_tiny_from_disk(&Serve::spawn(start), "starting");
}

/// The process number of the engine that was started last.
#[cfg(unix)]
fn engine_pid(data: &std::path::Path) -> String {
    let log = std::fs::read_to_string(data.join("serve.log")).unwrap();
    let line = log
        .lines()
        .rfind(|line| line.contains(r#""event":"engine_started""#))
        .unwrap();
    serde_json::from_str::<Value>(line).unwrap()["pid"].to_string()
}

#[cfg(unix)]
fn signal(pid: &str, name: &str) {
    let done = std::process::Command::new("kill")
        .args([name, pid])
        .status()
        .unwrap();
    assert!(done.success());
}

/// The engine is stopped by the system: it runs, but gives no answer.
#[cfg(unix)]
#[test]
fn what_was_last_heard_is_kept_while_the_engine_is_silent() {
    let (_root, data) = folder();
    add_tiny_model(&data);
    let serve = Serve::with_engine(&data);
    serve.load_tiny();
    assert_eq!(tiny(&serve)["state"], "loaded");
    let pid = engine_pid(&data);
    signal(&pid, "-STOP");
    let shown = tiny(&serve);
    signal(&pid, "-CONT");
    assert_eq!(shown["state"], "loaded", "{shown}");
}

/// An engine that was started anew has nothing loaded: what the one before it
/// said must not be shown for it, also while it is silent.
#[cfg(unix)]
#[test]
fn what_an_earlier_engine_said_is_not_shown_for_a_new_one() {
    let (_root, data) = folder();
    add_tiny_model(&data);
    let serve = Serve::with_engine(&data);
    serve.load_tiny();
    assert_eq!(tiny(&serve)["state"], "loaded");
    let first = engine_pid(&data);
    let answer = serve.submit("/api/engine/restart", "application/json", b"");
    assert!(answer.status < 300, "{}", answer.body);
    let asked = std::time::Instant::now();
    while engine_pid(&data) == first {
        assert!(asked.elapsed() < std::time::Duration::from_secs(30));
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    serve.wait_for("running");
    // Silent before anyone has asked it for its models.
    let second = engine_pid(&data);
    signal(&second, "-STOP");
    let shown = tiny(&serve);
    signal(&second, "-CONT");
    assert_eq!(shown["state"], "ready", "{shown}");
}

/// Programs that never answer stand where `df`, `sysctl` and `vm_stat` are.
#[cfg(unix)]
#[test]
fn a_system_program_that_hangs_does_not_hold_the_list() {
    let (root, data) = folder();
    let tools = root.path().join("tools");
    std::fs::create_dir(&tools).unwrap();
    let hangs = crate::support::program(root.path(), "exec sleep 20");
    for name in ["df", "sysctl", "vm_stat"] {
        std::fs::copy(&hangs, tools.join(name)).unwrap();
    }
    let mut start = command(&data, free_port());
    start.arg("--engine").arg(data.join("no-engine"));
    let path = std::env::var("PATH").unwrap();
    start.env("PATH", format!("{}:{path}", tools.display()));
    let serve = Serve::spawn(start);
    let asked = std::time::Instant::now();
    let list = serve.fetch("/api/models");
    let took = asked.elapsed();
    assert!(took < std::time::Duration::from_secs(8), "{took:?}");
    assert_eq!(list["disk_free_bytes"], Value::Null, "{list}");
}
