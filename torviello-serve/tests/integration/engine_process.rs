// Copyright (c) 2026 Torviello.
//! The real engine under the real Serve: T-PROC-2 and T-PROC-6 (F1 to F3).

#[cfg(unix)]
use std::time::{Duration, Instant};

use crate::support::{Serve, command, folder, free_port};

#[cfg(unix)]
const LIMIT: Duration = Duration::from_secs(5);

#[test]
fn a_missing_engine_is_said_and_serve_runs() {
    let (_root, data) = folder();
    let mut start = command(&data, free_port());
    start.arg("--engine").arg(data.join("no-engine"));
    let serve = Serve::spawn(start);
    let status = serve.fetch("/api/status");
    assert_eq!(status["engine"]["state"], "stopped");
    assert!(
        status["engine"]["reason"]
            .as_str()
            .unwrap()
            .contains("missing"),
        "{status}"
    );
    let answer = serve.submit("/engine/classify", "application/json", b"{}");
    assert_eq!(
        (answer.status, &answer.json()["code"]),
        (503, &"engine_unavailable".into())
    );
}

#[test]
fn a_running_engine_is_described() {
    let (_root, data) = folder();
    let serve = Serve::with_engine(&data);
    let engine = serve.fetch("/api/status")["engine"].clone();
    assert!(
        engine["version"].is_string() && engine["device"].is_string(),
        "{engine}"
    );
    assert!(
        engine["memory_bytes"].as_u64().unwrap() > 1 << 20,
        "{engine}"
    );
    assert!(engine["started_at"].as_u64().unwrap() > 1_700_000_000_000);
    assert!(engine["reason"].is_null());
    let log = std::fs::read_to_string(data.join("serve.log")).unwrap();
    for event in ["engine_started", "engine_ready"] {
        assert!(log.contains(&format!(r#""event":"{event}""#)), "{log}");
    }
}

#[cfg(unix)]
mod signals {
    use std::io::Write;
    use std::net::TcpStream;
    use std::path::Path;
    use std::process::Command;

    use serde_json::Value;

    use super::*;

    /// Says a measured time to whoever runs the tests with `--nocapture`.
    fn say(line: &str) {
        let _ = writeln!(std::io::stderr(), "{line}");
    }

    /// The process number of the engine that was started last.
    fn engine_pid(data: &Path) -> u32 {
        let log = std::fs::read_to_string(data.join("serve.log")).unwrap();
        let line = log
            .lines()
            .rfind(|line| line.contains(r#""event":"engine_started""#))
            .unwrap_or_else(|| panic!("{log}"));
        let line: Value = serde_json::from_str(line).unwrap();
        u32::try_from(line["pid"].as_u64().unwrap()).unwrap()
    }

    /// A new engine can be up between two questions, so `restarting` itself
    /// may never be seen here.
    fn wait_for_another(serve: &Serve, data: &Path, than: u32) {
        let asked = Instant::now();
        while engine_pid(data) == than {
            assert!(asked.elapsed() < Duration::from_secs(20), "no new engine");
            std::thread::sleep(Duration::from_millis(5));
        }
        serve.wait_for("running");
    }

    fn end_serve(how: &str, busy: bool) {
        let (_root, data) = folder();
        let mut serve = Serve::with_engine(&data);
        let engine = engine_pid(&data);
        let _request = busy.then(|| {
            // A request whose body never ends keeps the engine at work.
            let mut client = TcpStream::connect(("127.0.0.1", serve.port)).unwrap();
            let head = format!(
                "POST /engine/classify HTTP/1.1\r\nhost: 127.0.0.1:{}\r\ncontent-length: 100\r\n\r\nabc",
                serve.port
            );
            client.write_all(head.as_bytes()).unwrap();
            std::thread::sleep(Duration::from_millis(500));
            client
        });
        assert!(alive(engine));
        let asked = Instant::now();
        signal(serve.child.id(), how);
        let took = gone_within(engine, asked, LIMIT);
        let status = serve.child.wait().unwrap();
        say(&format!(
            "F3 {how} busy={busy}: engine gone after {took:?}, serve {status}"
        ));
        if how != "KILL" {
            assert!(status.success(), "{status}");
            assert!(asked.elapsed() < LIMIT + Duration::from_secs(1));
        }
    }

    #[test]
    fn killing_serve_ends_an_idle_engine() {
        end_serve("KILL", false);
    }

    #[test]
    fn killing_serve_ends_an_engine_with_a_request_running() {
        end_serve("KILL", true);
    }

    #[test]
    fn interrupting_serve_ends_the_engine_first() {
        end_serve("INT", false);
    }

    #[test]
    fn terminating_serve_ends_the_engine_first() {
        end_serve("TERM", true);
    }

    /// F1 and F2.
    #[test]
    fn a_killed_engine_is_started_again_once_and_then_left_stopped() {
        let (_root, data) = folder();
        let serve = Serve::with_engine(&data);
        let first = engine_pid(&data);
        let killed = Instant::now();
        signal(first, "KILL");
        wait_for_another(&serve, &data, first);
        say(&format!("F1: running again after {:?}", killed.elapsed()));
        let second = engine_pid(&data);
        assert_ne!(first, second);
        let log = || std::fs::read_to_string(data.join("serve.log")).unwrap();
        assert!(
            log().contains(r#""event":"engine_exited""#) && log().contains(r#""restarting":true"#)
        );
        let killed = Instant::now();
        signal(second, "KILL");
        serve.wait_for("stopped");
        say(&format!("F2: stopped after {:?}", killed.elapsed()));
        assert!(serve.fetch("/api/status")["engine"]["reason"].is_string());
        assert!(
            log().contains(r#""event":"engine_gave_up""#)
                && log().contains(r#""exits_in_minute":2"#)
        );
        std::thread::sleep(Duration::from_secs(1));
        assert_eq!(serve.fetch("/api/status")["engine"]["state"], "stopped");
        assert_eq!(engine_pid(&data), second, "no third start");

        let answer = serve.submit("/api/engine/restart", "application/json", b"");
        assert_eq!(answer.status, 202);
        serve.wait_for("running");
        // The count starts again.
        let third = engine_pid(&data);
        signal(third, "KILL");
        wait_for_another(&serve, &data, third);
    }

    #[test]
    fn a_restart_of_a_running_engine_gives_a_new_one() {
        let (_root, data) = folder();
        let serve = Serve::with_engine(&data);
        let first = engine_pid(&data);
        assert_eq!(
            serve
                .submit("/api/engine/restart", "application/json", b"")
                .status,
            202
        );
        let asked = Instant::now();
        while engine_pid(&data) == first {
            assert!(asked.elapsed() < crate::support::PATIENCE);
            std::thread::sleep(Duration::from_millis(20));
        }
        serve.wait_for("running");
        assert!(!alive(first));
    }

    /// The secret is in the engine's environment and nowhere else.
    #[test]
    fn the_engine_secret_is_in_no_argument_log_answer_or_error() {
        let (_root, data) = folder();
        crate::support::add_tiny_model(&data);
        let mut start = command(&data, free_port());
        start.arg("--engine").arg(crate::support::engine_program());
        start.env("RUST_LOG", "debug").env(
            "TORCH_AUTH_JWT_SECRET",
            "a-secret-of-the-persons-own-shell-000000",
        );
        let serve = Serve::spawn(start);
        serve.wait_for("running");
        let pid = engine_pid(&data).to_string();
        let ps = |arguments: &[&str]| {
            let shown = std::process::Command::new("ps")
                .args(arguments)
                .args(["-p", &pid])
                .output()
                .unwrap();
            String::from_utf8_lossy(&shown.stdout).into_owned()
        };
        let with_environment = if cfg!(target_os = "linux") {
            std::fs::read_to_string(format!("/proc/{pid}/environ"))
                .unwrap()
                .replace('\0', " ")
        } else {
            ps(&["-Eww", "-o", "command="])
        };
        let secret = with_environment
            .split_whitespace()
            .find_map(|word| word.strip_prefix("TORCH_AUTH_JWT_SECRET="))
            .expect("the environment of one's own process can be read")
            .to_owned();
        assert_eq!(secret.len(), 64, "a new one, not the shell's");
        let mut seen = ps(&["-ww", "-o", "command="]);
        serve.load_tiny();
        for answer in [
            serve.classify_tiny(),
            serve.submit("/engine/classify", "application/json", b"not json"),
            serve.submit("/engine/models/nope/load", "application/json", b""),
            serve.submit("/engine/system", "application/json", b""),
        ] {
            seen.push_str(&answer.headers.join("\n"));
            seen.push_str(&answer.body);
        }
        for path in [
            "/api/status",
            "/api/logs?level=debug",
            "/api/requests",
            "/api/activity",
        ] {
            seen.push_str(&serve.fetch(path).to_string());
        }
        seen.push_str(&std::fs::read_to_string(data.join("serve.log")).unwrap());
        for entry in std::fs::read_dir(data.join("engine")).unwrap() {
            seen.push_str(&String::from_utf8_lossy(
                &std::fs::read(entry.unwrap().path()).unwrap(),
            ));
        }
        assert!(!seen.contains(&secret), "the secret was shown");
    }

    fn signal(pid: u32, signal: &str) {
        let done = Command::new("kill")
            .arg(format!("-{signal}"))
            .arg(pid.to_string())
            .status()
            .unwrap();
        assert!(done.success(), "kill -{signal} {pid}");
    }

    fn alive(pid: u32) -> bool {
        let shown = Command::new("ps")
            .args(["-o", "stat=", "-p", &pid.to_string()])
            .output()
            .unwrap();
        let state = String::from_utf8_lossy(&shown.stdout);
        !state.trim().is_empty() && !state.trim().starts_with('Z')
    }

    /// How long `pid` took to go; a panic after `limit`.
    fn gone_within(pid: u32, since: Instant, limit: Duration) -> Duration {
        while alive(pid) {
            assert!(
                since.elapsed() < limit,
                "process {pid} still runs after {limit:?}"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        since.elapsed()
    }
}
