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

/// The engine is stopped by the system: it runs, but gives no answer.
#[cfg(unix)]
#[test]
fn what_was_last_heard_is_kept_while_the_engine_is_silent() {
    let (_root, data) = folder();
    add_tiny_model(&data);
    let serve = Serve::with_engine(&data);
    serve.load_tiny();
    assert_eq!(tiny(&serve)["state"], "loaded");
    let log = std::fs::read_to_string(data.join("serve.log")).unwrap();
    let line = log
        .lines()
        .rfind(|line| line.contains(r#""event":"engine_started""#))
        .unwrap();
    let pid = serde_json::from_str::<Value>(line).unwrap()["pid"].to_string();
    let signal = |name: &str| {
        let done = std::process::Command::new("kill")
            .args([name, &pid])
            .status()
            .unwrap();
        assert!(done.success());
    };
    signal("-STOP");
    let shown = tiny(&serve);
    signal("-CONT");
    assert_eq!(shown["state"], "loaded", "{shown}");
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
