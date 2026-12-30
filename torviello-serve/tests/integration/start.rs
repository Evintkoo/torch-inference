// Copyright (c) 2026 Torviello.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(30);

/// A data folder of its own, with the spaces and letters of T-PROC-5.
fn folder() -> (tempfile::TempDir, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("my data é").join("Torviello Serve");
    (root, data)
}

fn command(data: &Path, port: u16) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_torviello-serve"));
    command.arg("--no-open").arg("--data-dir").arg(data);
    command.arg("--port").arg(port.to_string());
    command.env_remove("RUST_LOG").stdin(Stdio::null());
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    command
}

/// A running Serve, killed without warning when dropped.
struct Serve {
    child: Child,
    port: u16,
    stdout: Option<BufReader<ChildStdout>>,
}

impl Serve {
    fn start(data: &Path, port: u16) -> Self {
        Self::spawn(command(data, port))
    }

    fn spawn(mut command: Command) -> Self {
        let mut child = command.spawn().unwrap();
        let mut stdout = BufReader::new(child.stdout.take().unwrap());
        // Made first, so that a start that says nothing is not left running.
        let mut serve = Self {
            child,
            port: 0,
            stdout: None,
        };
        let (line, stdout) = first_line(move || {
            let mut line = String::new();
            stdout.read_line(&mut line).unwrap();
            (line, stdout)
        });
        if line.is_empty() {
            let mut reason = String::new();
            serve
                .child
                .stderr
                .take()
                .unwrap()
                .read_to_string(&mut reason)
                .unwrap();
            panic!("Serve ended instead of starting: {reason}");
        }
        serve.port = port_in(&line);
        serve.stdout = Some(stdout);
        serve
    }
}

/// What `read` gives, or a panic when it takes too long.
fn first_line<T: Send + 'static>(read: impl FnOnce() -> T + Send + 'static) -> T {
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(read());
    });
    receive.recv_timeout(PATIENCE).expect("Serve said nothing")
}

/// A child that is killed when the test ends, also by a panic.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Drop for Serve {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn port_in(line: &str) -> u16 {
    let rest = line
        .split_once("http://127.0.0.1:")
        .unwrap_or_else(|| panic!("{line:?}"))
        .1;
    rest.split_once('/').unwrap().0.parse().unwrap()
}

/// Runs a start that is expected to end by itself.
fn run(mut command: Command) -> (bool, String, String) {
    let mut child = command.spawn().unwrap();
    let deadline = Instant::now() + PATIENCE;
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > deadline {
            child.kill().unwrap();
            panic!("the start did not end");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let output = child.wait_with_output().unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (
        output.status.success(),
        text(output.stdout),
        text(output.stderr),
    )
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn status(port: u16) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_read_timeout(Some(PATIENCE)).unwrap();
    let request =
        format!("GET /api/status HTTP/1.1\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

fn record(data: &Path) -> String {
    std::fs::read_to_string(data.join("serve.json")).unwrap()
}

#[test]
fn a_data_folder_with_spaces_and_accents_is_used() {
    let (_root, data) = folder();
    let serve = Serve::start(&data, free_port());
    assert!(status(serve.port).starts_with("HTTP/1.1 200"));
    assert!(record(&data).contains(&serve.port.to_string()));
    let log = std::fs::read_to_string(data.join("serve.log")).unwrap();
    assert!(log.contains(r#""event":"serve_started""#) && log.contains(r#""data_dir_ok":true"#));
    assert!(!log.contains("my data"), "a path must not be logged");
    assert!(!log.contains(r#""level":"debug""#));
}

#[test]
fn a_second_start_names_the_running_one_and_ends() {
    let (_root, data) = folder();
    let first = Serve::start(&data, free_port());
    let before = std::fs::read_to_string(data.join("serve.log")).unwrap();
    let (ok, out, err) = run(command(&data, free_port()));
    assert!(ok, "{err}");
    assert_eq!(port_in(&out), first.port);
    assert_eq!(
        std::fs::read_to_string(data.join("serve.log")).unwrap(),
        before
    );
    assert!(status(first.port).starts_with("HTTP/1.1 200"));
}

#[test]
fn a_record_left_by_a_crash_does_not_stop_a_start() {
    let (_root, data) = folder();
    let first = Serve::start(&data, free_port());
    let old = first.port;
    drop(first);
    assert!(
        record(&data).contains(&old.to_string()),
        "a kill leaves the record behind"
    );
    let again = Serve::start(&data, old);
    assert!(status(again.port).starts_with("HTTP/1.1 200"));
}

#[test]
fn starts_at_the_same_moment_give_one_serve() {
    let (_root, data) = folder();
    let port = free_port();
    let mut started: Vec<Running> = (0..2)
        .map(|_| Running(command(&data, port).spawn().unwrap()))
        .collect();
    let ports: Vec<u16> = started
        .iter_mut()
        .map(|child| {
            let mut out = BufReader::new(child.0.stdout.take().unwrap());
            port_in(&first_line(move || {
                let mut line = String::new();
                out.read_line(&mut line).unwrap();
                line
            }))
        })
        .collect();
    let deadline = Instant::now() + PATIENCE;
    let ended = loop {
        let ended = started
            .iter_mut()
            .filter_map(|child| child.0.try_wait().unwrap())
            .count();
        if ended > 0 || Instant::now() > deadline {
            break ended;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(ports[0], ports[1]);
    assert_eq!(ended, 1, "one serves and the other ends");
}

/// The record's port now belongs to a Serve of another data folder.
#[test]
fn a_record_that_points_at_another_serve_is_not_followed() {
    let (_one, other) = folder();
    let (_two, data) = folder();
    let stranger = Serve::start(&other, free_port());
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(
        data.join("serve.json"),
        format!("{{\"port\":{}}}", stranger.port),
    )
    .unwrap();
    let serve = Serve::start(&data, free_port());
    assert_ne!(serve.port, stranger.port);
    assert!(record(&data).contains(&serve.port.to_string()));
}

#[test]
fn a_taken_port_moves_serve_to_a_later_one() {
    let (_root, data) = folder();
    // With ten later ports to move to, which the last few numbers do not have.
    let (port, _taken) = std::iter::repeat_with(|| TcpListener::bind("127.0.0.1:0").unwrap())
        .map(|taken| (taken.local_addr().unwrap().port(), taken))
        .find(|(port, _)| *port < u16::MAX - 100)
        .unwrap();
    let serve = Serve::start(&data, port);
    assert!(
        serve.port > port && serve.port <= port + 10,
        "{port} -> {}",
        serve.port
    );
}

#[test]
fn eleven_taken_ports_end_the_start_with_a_reason() {
    // Below the range the system hands out by itself, so that no other test is
    // given one of these ports and then finds all of them held.
    let (first, _held) = (20_000..30_000)
        .step_by(11)
        .find_map(|first| {
            let held: Vec<_> = (first..first + 11)
                .map_while(|port| TcpListener::bind(("127.0.0.1", port)).ok())
                .collect();
            (held.len() == 11).then_some((first, held))
        })
        .expect("eleven ports in a row");
    let (_root, data) = folder();
    let (ok, out, err) = run(command(&data, first));
    assert!(!ok);
    assert!(out.is_empty() && err.contains("port"), "{out:?} {err:?}");
    assert_logged_failure(&data, "no_free_port");
}

fn assert_logged_failure(data: &Path, reason: &str) {
    let log = std::fs::read_to_string(data.join("serve.log")).unwrap_or_default();
    let line = format!(r#""reason":"{reason}""#);
    assert!(
        log.contains(r#""event":"serve_start_failed""#) && log.contains(&line),
        "{log}"
    );
}

#[test]
fn a_serve_that_holds_the_folder_and_does_not_answer_is_named_in_the_log() {
    let (_root, data) = folder();
    std::fs::create_dir_all(&data).unwrap();
    let _held = torviello_serve::infrastructure::instance::claim(&data)
        .unwrap()
        .expect("free");
    let (ok, out, err) = run(command(&data, free_port()));
    assert!(!ok && out.is_empty(), "{out:?}");
    assert!(err.contains("does not answer"), "{err:?}");
    assert_logged_failure(&data, "other_serve_silent");
}

#[test]
fn a_record_that_cannot_be_written_is_reported_and_serve_runs() {
    let (_root, data) = folder();
    std::fs::create_dir_all(data.join("serve.json.new")).unwrap();
    let serve = Serve::start(&data, free_port());
    assert!(status(serve.port).starts_with("HTTP/1.1 200"));
    let log = std::fs::read_to_string(data.join("serve.log")).unwrap();
    assert!(log.contains(r#""data_dir_ok":false"#), "{log}");
}

/// With no file to write to, standard error is the only place left.
#[test]
fn a_log_that_cannot_be_opened_is_reported_and_serve_runs() {
    let (_root, data) = folder();
    std::fs::create_dir_all(data.join("serve.log")).unwrap();
    let mut serve = Serve::start(&data, free_port());
    assert!(status(serve.port).starts_with("HTTP/1.1 200"));
    let mut error = BufReader::new(serve.child.stderr.take().unwrap());
    let line = first_line(move || {
        let mut line = String::new();
        error.read_line(&mut line).unwrap();
        line
    });
    assert!(line.contains(r#""data_dir_ok":false"#), "{line}");
}

/// Browsers leave port 80 out of `Host`, and lower ports need rights.
#[test]
fn a_port_below_1024_is_refused() {
    let (_root, data) = folder();
    for port in [0, 80, 1023] {
        let (ok, _, err) = run(command(&data, port));
        assert!(!ok && err.contains("usage"), "{port}: {err}");
    }
    assert!(!data.exists());
}

#[test]
fn debugging_adds_step_lines() {
    let (_root, data) = folder();
    let mut start = command(&data, free_port());
    start.env("RUST_LOG", "debug");
    drop(Serve::spawn(start));
    let log = std::fs::read_to_string(data.join("serve.log")).unwrap();
    assert!(log.contains(r#""step":"port_bound""#), "{log}");
}

#[test]
fn an_unknown_option_is_refused_before_anything_starts() {
    let (_root, data) = folder();
    let mut start = command(&data, free_port());
    start.arg("--everywhere");
    let (ok, _, err) = run(start);
    assert!(!ok);
    assert!(err.contains("--no-open"), "{err}");
    assert!(!data.exists());
}
