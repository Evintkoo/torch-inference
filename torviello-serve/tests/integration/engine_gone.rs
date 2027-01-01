// Copyright (c) 2026 Torviello.
//! An engine that dies or hangs: nothing more is sent to it, and a hung one is
//! treated as a crash (FR-5).

use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::Value;
use torviello_serve::application::engine_process::{EngineProcess, Phase, Settings};
use torviello_serve::domain::health::HealthRule;
use torviello_serve::domain::history::History;
use torviello_serve::infrastructure::log::Log;

use crate::support::{Serve, broken_engine, command, engine_program, folder, free_port, kept};

fn start(data: &Path, program: std::path::PathBuf, health: HealthRule) -> EngineProcess {
    std::fs::create_dir_all(data).unwrap();
    EngineProcess::start(Settings {
        program,
        data: data.to_path_buf(),
        kept: kept(data),
        debug: false,
        start_limit: Duration::from_secs(30),
        health,
        registry: "models = []".into(),
        log: Arc::new(Log::open(data, 1_000_000, false).unwrap()),
        history: Arc::new(History::default()),
    })
    .unwrap()
}

async fn until(what: &str, mut holds: impl FnMut() -> bool, limit: Duration) {
    let asked = Instant::now();
    while !holds() {
        assert!(asked.elapsed() < limit, "not {what} after {limit:?}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

#[tokio::test]
async fn the_address_of_a_dead_engine_is_withdrawn_at_once() {
    let (root, data) = folder();
    let died = root.path().join("died");
    let program = broken_engine(root.path(), "/system", &died);
    let health = HealthRule {
        limit: Duration::from_secs(20),
        ..HealthRule::default()
    };
    let engine = start(&data, program, health);
    until(
        "ready",
        || engine.upstream().is_some(),
        Duration::from_secs(30),
    )
    .await;
    let upstream = engine.upstream().unwrap();
    // Not before the address is taken, which lasts until it dies.
    std::fs::write(root.path().join("died.now"), "").unwrap();
    // The check that runs when it dies is left without an answer.
    until("dead", || died.exists(), Duration::from_secs(30)).await;
    until(
        "withdrawn",
        || engine.upstream().is_none(),
        Duration::from_secs(5),
    )
    .await;
    // Calls under way are told too, not only when the next engine is ready.
    assert!(upstream.gone.has_changed().is_err());
    engine.stop().await;
}

/// The process number of the engine that was started last.
fn engine_pid(data: &Path) -> String {
    let log = std::fs::read_to_string(data.join("serve.log")).unwrap();
    let line = log
        .lines()
        .rfind(|line| line.contains(r#""event":"engine_started""#))
        .unwrap();
    serde_json::from_str::<Value>(line).unwrap()["pid"].to_string()
}

fn signal(name: &str, pid: &str) {
    let done = Command::new("kill").args([name, pid]).status().unwrap();
    assert!(done.success(), "kill {name} {pid}");
}

/// The real engine, stopped by the system: it holds its port and says nothing.
#[tokio::test]
async fn an_engine_that_stops_answering_is_replaced_once_and_then_left_stopped() {
    let (_root, data) = folder();
    let health = HealthRule {
        every: Duration::from_millis(200),
        limit: Duration::from_secs(2),
        misses: 3,
    };
    let engine = start(&data, engine_program(), health);
    let running = || engine.status().state == Phase::Running;
    let patience = Duration::from_secs(30);
    until("running", running, patience).await;
    let first = engine_pid(&data);
    signal("-STOP", &first);
    until(
        "replaced",
        || running() && engine_pid(&data) != first,
        patience,
    )
    .await;
    let second = engine_pid(&data);
    signal("-STOP", &second);
    until(
        "stopped",
        || engine.status().state == Phase::Stopped,
        patience,
    )
    .await;
    let reason = engine.status().reason.unwrap();
    assert!(reason.contains("answering"), "{reason}");
    assert!(engine.upstream().is_none());
    engine.stop().await;
    let log = std::fs::read_to_string(data.join("serve.log")).unwrap();
    assert!(log.contains(r#""event":"engine_unresponsive""#), "{log}");
    assert!(log.contains(r#""reason":"hung""#), "{log}");
}

/// It dies while it is first asked what it is: before anybody is told its
/// address.
#[tokio::test]
async fn an_engine_that_dies_while_described_was_never_ready() {
    let (root, data) = folder();
    let died = root.path().join("died");
    let program = broken_engine(root.path(), "describe", &died);
    let engine = start(&data, program, HealthRule::default());
    let patience = Duration::from_secs(30);
    let given_up = || {
        assert!(engine.upstream().is_none(), "a dead engine's address");
        engine.status().state == Phase::Stopped
    };
    until("given up", given_up, patience).await;
    engine.stop().await;
    let log = std::fs::read_to_string(data.join("serve.log")).unwrap();
    assert!(!log.contains("engine_ready"), "{log}");
    assert!(log.contains(r#""reason":"not_ready""#), "{log}");
}

/// Ended once from outside, then silent: the reason says both.
#[tokio::test]
async fn a_crash_then_a_hang_is_said_as_that() {
    let (_root, data) = folder();
    let health = HealthRule {
        every: Duration::from_millis(200),
        limit: Duration::from_secs(2),
        misses: 3,
    };
    let engine = start(&data, engine_program(), health);
    let running = || engine.status().state == Phase::Running;
    let patience = Duration::from_secs(30);
    until("running", running, patience).await;
    let first = engine_pid(&data);
    signal("-KILL", &first);
    until(
        "replaced",
        || running() && engine_pid(&data) != first,
        patience,
    )
    .await;
    signal("-STOP", &engine_pid(&data));
    until(
        "stopped",
        || engine.status().state == Phase::Stopped,
        patience,
    )
    .await;
    let reason = engine.status().reason.unwrap();
    assert!(reason.contains("by itself"), "{reason}");
    engine.stop().await;
    let log = std::fs::read_to_string(data.join("serve.log")).unwrap();
    assert!(log.contains(r#""reason":"crashed_and_hung""#), "{log}");
}

#[tokio::test]
async fn checks_missed_now_and_then_are_not_a_hang() {
    let (root, data) = folder();
    let missed = root.path().join("missed");
    let health = HealthRule {
        every: Duration::from_millis(50),
        limit: Duration::from_secs(5),
        misses: 2,
    };
    let engine = start(&data, broken_engine(root.path(), "flaky", &missed), health);
    let count = || std::fs::read_to_string(&missed).map_or(0, |text| text.lines().count());
    until("missing checks", || count() >= 5, Duration::from_secs(30)).await;
    assert_eq!(
        engine.status().state,
        Phase::Running,
        "{:?}",
        engine.status()
    );
    engine.stop().await;
    let log = std::fs::read_to_string(data.join("serve.log")).unwrap();
    assert!(!log.contains("engine_unresponsive"), "{log}");
}

#[test]
fn a_call_the_dead_engine_still_holds_is_answered() {
    let (root, data) = folder();
    let program = broken_engine(root.path(), "/classify", &root.path().join("died"));
    let mut start = command(&data, free_port());
    start.arg("--engine").arg(program);
    let serve = Serve::spawn(start);
    serve.wait_for("running");
    let answer = serve.submit("/engine/classify", "application/json", b"{}");
    assert_eq!(answer.status, 502, "{}", answer.body);
}

/// Standard error that nobody reads and an engine that does not end when asked:
/// Serve still ends within the five seconds of FR-4.
#[test]
fn the_end_takes_under_five_seconds_with_everything_stuck() {
    let (root, data) = folder();
    let program = crate::support::program(root.path(), "exec sleep 30");
    let (unread, mut pipe) = std::io::pipe().unwrap();
    let theirs = pipe.try_clone().unwrap();
    // Fills the pipe and stays blocked until the reading end goes.
    let filler = std::thread::spawn(move || {
        let _ = std::io::Write::write_all(&mut pipe, &vec![b'x'; 1 << 22]);
    });
    std::thread::sleep(Duration::from_millis(300));
    let mut start = command(&data, free_port());
    start.arg("--engine").arg(program).stderr(theirs);
    let mut serve = Serve::spawn(start);
    let started = data.join("serve.log");
    let asked = Instant::now();
    while !std::fs::read_to_string(&started).is_ok_and(|log| log.contains("engine_started")) {
        assert!(asked.elapsed() < crate::support::PATIENCE);
        std::thread::sleep(Duration::from_millis(20));
    }
    let asked = Instant::now();
    signal("-INT", &serve.child.id().to_string());
    while serve.child.try_wait().unwrap().is_none() {
        assert!(
            asked.elapsed() < Duration::from_secs(20),
            "Serve did not end"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let took = asked.elapsed();
    drop(unread);
    filler.join().unwrap();
    assert!(took < Duration::from_secs(5), "{took:?}");
}

/// The stand-in is not left behind by a test that fails or is stopped.
#[test]
fn the_stand_in_ends_when_its_input_closes() {
    let (root, _) = folder();
    let program = broken_engine(root.path(), "none", &root.path().join("died"));
    let mut child = Command::new(program)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(500));
    assert!(child.try_wait().unwrap().is_none());
    drop(child.stdin.take());
    let asked = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if asked.elapsed() >= Duration::from_secs(10) {
            let _ = child.kill();
            panic!("still there after its input closed");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}
