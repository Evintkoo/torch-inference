// Copyright (c) 2026 Torviello.
//! What a parent process relies on, against the real process: T-PROC-1 (FR-4),
//! the engine stops when its standard input closes, only when asked to; and it
//! reports the address it listens on.
#[path = "../support/process.rs"]
mod process;

use std::io::{Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

const SECRET: &str = "parent-exit-test-secret-0123456789-abcdef";

struct Engine {
    child: Child,
    port: u16,
    root: PathBuf,
}

impl Drop for Engine {
    fn drop(&mut self) {
        process::stop(&mut self.child);
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// Start an engine with every standard stream a pipe to this process, as a
/// parent that runs it would, and wait until it answers.
fn start(name: &str, setting: Option<&str>, stdin: Stdio) -> Engine {
    let port = TcpListener::bind("127.0.0.1:0")
        .expect("port")
        .local_addr()
        .expect("addr")
        .port();
    start_on(name, port, setting, stdin)
}

fn start_on(name: &str, port: u16, setting: Option<&str>, stdin: Stdio) -> Engine {
    let root = std::env::temp_dir().join(format!(
        "torviello-parent-{name}-{port}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&root).expect("dir");
    let mut command = Command::new(env!("CARGO_BIN_EXE_torviello-engine"));
    command.env_remove("TORCH_EXIT_ON_STDIN_CLOSE");
    if let Some(value) = setting {
        command.env("TORCH_EXIT_ON_STDIN_CLOSE", value);
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let child = command
        .env("TORCH_PORT", port.to_string())
        .env("TORCH_AUTH_JWT_SECRET", SECRET)
        .env("TORCH_MODEL_ROOT", root.join("models"))
        .env(
            "TORCH_MODEL_REGISTRY",
            manifest.join("../../config/model-registry.toml"),
        )
        .env(
            "TORCH_DATABASE_URL",
            format!("sqlite://{}/e.db", root.display()),
        )
        .stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    Engine { child, port, root }
}

fn wait_alive(engine: &Engine) {
    for _ in 0..200 {
        if TcpStream::connect(("127.0.0.1", engine.port)).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("engine did not start");
}

fn exit_within(engine: &mut Engine, limit: Duration) -> Option<ExitStatus> {
    let begun = Instant::now();
    while begun.elapsed() < limit {
        if let Some(status) = engine.child.try_wait().expect("wait") {
            return Some(status);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

fn token() -> String {
    let claims = serde_json::json!({
        "sub": "p", "roles": ["operator", "inference"], "exp": 4_102_444_800_u64
    });
    jsonwebtoken::encode(
        &jsonwebtoken::Header::default(),
        &claims,
        &jsonwebtoken::EncodingKey::from_secret(SECRET.as_bytes()),
    )
    .expect("token")
}

/// Close every pipe at once, as the death of the parent does.
fn abandon(engine: &mut Engine) {
    drop(engine.child.stdin.take());
    drop(engine.child.stdout.take());
    drop(engine.child.stderr.take());
}

#[test]
fn a_closed_standard_input_stops_the_engine_and_bytes_do_not() {
    let mut engine = start("closed", Some("true"), Stdio::piped());
    wait_alive(&engine);
    let stdin = engine.child.stdin.as_mut().expect("pipe");
    stdin.write_all(b"ignored\nbytes").expect("write");
    stdin.flush().expect("flush");
    assert!(exit_within(&mut engine, Duration::from_secs(1)).is_none());
    abandon(&mut engine);
    let status = exit_within(&mut engine, Duration::from_secs(5)).expect("stopped");
    assert!(status.success(), "{status}");
}

/// A request that never finishes holds the graceful stop to its limit.
#[test]
fn a_running_request_does_not_hold_the_engine_past_five_seconds() {
    let mut engine = start("request", Some("true"), Stdio::piped());
    wait_alive(&engine);
    let mut client = TcpStream::connect(("127.0.0.1", engine.port)).expect("connect");
    // With a token the engine reads the body, which never comes.
    let token = token();
    let head = format!(
        "POST /classify HTTP/1.1\r\nhost: x\r\nauthorization: Bearer {token}\r\n\
         content-length: 100\r\n\r\nabc"
    );
    client.write_all(head.as_bytes()).expect("partial request");
    std::thread::sleep(Duration::from_millis(200));
    let asked = Instant::now();
    abandon(&mut engine);
    let status = exit_within(&mut engine, Duration::from_secs(5)).expect("stopped");
    assert!(status.success(), "{status}");
    let waited = asked.elapsed();
    assert!(
        waited >= Duration::from_secs(3),
        "the request was waited for: {waited:?}"
    );
}

/// One request on its own connection; the whole answer as text.
fn call(engine: &Engine, method: &str, uri: &str, body: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", engine.port)).expect("connect");
    let head = format!(
        "{method} {uri} HTTP/1.1\r\nhost: x\r\nconnection: close\r\nauthorization: Bearer {}\r\n\
         content-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
        token(),
        body.len()
    );
    stream.write_all(head.as_bytes()).expect("request");
    let mut answer = String::new();
    stream.read_to_string(&mut answer).expect("answer");
    answer
}

/// The hash of a large file keeps a thread busy that no signal interrupts. The
/// next start removes what the download left.
#[test]
fn a_running_download_does_not_hold_the_engine_past_five_seconds() {
    let mut engine = start("download", Some("true"), Stdio::piped());
    wait_alive(&engine);
    let models = engine.root.join("models");
    let large = std::fs::File::create(models.join("large.bin")).expect("source");
    large.set_len(768 << 20).expect("sparse");
    let answer = call(
        &engine,
        "POST",
        "/models/engine-demo-tensor/download",
        r#"{"source":{"scheme":"local","path":"large.bin"}}"#,
    );
    assert!(answer.starts_with("HTTP/1.1 202"), "{answer}");
    let status = "/models/engine-demo-tensor/status";
    let mut state = String::new();
    for _ in 0..600 {
        state = call(&engine, "GET", status, "");
        if state.contains("\"verifying\"") {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(state.contains("\"verifying\""), "{state}");
    let asked = Instant::now();
    abandon(&mut engine);
    let status = exit_within(&mut engine, Duration::from_secs(5)).expect("stopped");
    assert!(status.success(), "{status} after {:?}", asked.elapsed());
}

/// Too few file descriptors for the runtime: the process says so.
#[cfg(unix)]
#[test]
fn a_runtime_that_cannot_start_says_why() {
    let libraries = std::env::var("DYLD_LIBRARY_PATH").unwrap_or_default();
    let output = Command::new("sh")
        .args([
            "-c",
            "ulimit -n 4; DYLD_LIBRARY_PATH=\"$2\" exec \"$1\"",
            "sh",
        ])
        .arg(env!("CARGO_BIN_EXE_torviello-engine"))
        .arg(libraries)
        .output()
        .expect("run");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(said.contains("the runtime could not start"), "{said}");
}

#[test]
fn with_the_setting_off_a_closed_standard_input_stops_nothing() {
    for (name, setting) in [("unset", None), ("false", Some("false"))] {
        let mut engine = start(name, setting, Stdio::piped());
        wait_alive(&engine);
        drop(engine.child.stdin.take());
        assert!(
            exit_within(&mut engine, Duration::from_secs(2)).is_none(),
            "{name}"
        );
    }
    let mut engine = start("null", None, Stdio::null());
    wait_alive(&engine);
    assert!(exit_within(&mut engine, Duration::from_secs(2)).is_none());
}

/// The `port` of the engine's `listening` line.
fn reported_port(engine: &mut Engine) -> u16 {
    let out = std::io::BufReader::new(engine.child.stdout.take().expect("pipe"));
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        // Read on, so that a full pipe does not hold the engine.
        for line in std::io::BufRead::lines(out).map_while(Result::ok) {
            let line: serde_json::Value = serde_json::from_str(&line).unwrap_or_default();
            if line["fields"]["event"] == "listening" {
                let _ = send.send(line["fields"]["port"].as_u64());
            }
        }
    });
    let port = receive
        .recv_timeout(Duration::from_secs(20))
        .expect("a line");
    u16::try_from(port.expect("a number")).expect("a port")
}

/// Port 0 leaves the choice to the system, so only the engine knows the port: a
/// parent reads it from the engine's own output and no other program can have it.
#[test]
fn the_engine_reports_the_port_it_listens_on() {
    let mut chosen = start_on("zero", 0, Some("true"), Stdio::piped());
    let port = reported_port(&mut chosen);
    assert_ne!(port, 0);
    chosen.port = port;
    let answer = call(&chosen, "GET", "/health/live", "");
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    let mut fixed = start("fixed", Some("true"), Stdio::piped());
    assert_eq!(reported_port(&mut fixed), fixed.port);
}

#[test]
fn a_value_that_is_not_true_or_false_is_refused_at_start() {
    let mut engine = start("refused", Some("yes"), Stdio::piped());
    let status = exit_within(&mut engine, Duration::from_secs(10)).expect("refused");
    assert_eq!(status.code(), Some(2));
}
