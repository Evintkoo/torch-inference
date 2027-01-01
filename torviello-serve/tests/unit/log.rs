// Copyright (c) 2026 Torviello.

use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

use serde_json::Value;
use torviello_serve::domain::origin::Refused;
use torviello_serve::infrastructure::log::Log;

fn lines(folder: &Path) -> Vec<Value> {
    let text = std::fs::read_to_string(folder.join("serve.log")).unwrap_or_default();
    text.lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn serve_started_says_version_port_and_that_no_engine_is_known() {
    let folder = tempfile::tempdir().unwrap();
    Log::open(folder.path(), 1_000_000, false)
        .unwrap()
        .serve_started(8421, true);
    let line = &lines(folder.path())[0];
    assert_eq!(line["event"], "serve_started");
    assert_eq!(line["level"], "info");
    assert_eq!(line["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(line["port"], 8421);
    assert_eq!(line["data_dir_ok"], true);
    assert!(line["at"].as_u64().unwrap() > 1_700_000_000_000);
}

#[test]
fn request_refused_is_written_at_most_once_a_second() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::open(folder.path(), 1_000_000, false).unwrap();
    for _ in 0..20 {
        log.request_refused(Refused::Host);
    }
    assert_eq!(lines(folder.path()).len(), 1);
    sleep(Duration::from_millis(1050));
    log.request_refused(Refused::Origin);
    let written = lines(folder.path());
    assert_eq!(written.len(), 2);
    assert_eq!(written[0]["event"], "request_refused");
    assert_eq!(written[0]["level"], "warn");
    assert_eq!(written[0]["reason"], "host");
    assert_eq!(written[1]["reason"], "origin");
}

#[test]
fn step_lines_are_written_only_when_debugging() {
    let folder = tempfile::tempdir().unwrap();
    Log::open(folder.path(), 1_000_000, false)
        .unwrap()
        .step("port_bound");
    assert_eq!(lines(folder.path()), Vec::<Value>::new());
    Log::open(folder.path(), 1_000_000, true)
        .unwrap()
        .step("port_bound");
    let line = &lines(folder.path())[0];
    assert_eq!(
        (&line["event"], &line["level"]),
        (&"step".into(), &"debug".into())
    );
    assert_eq!(line["step"], "port_bound");
}

#[test]
fn the_log_keeps_three_files_no_larger_than_the_limit() {
    let folder = tempfile::tempdir().unwrap();
    let log = Log::open(folder.path(), 400, true).unwrap();
    for _ in 0..40 {
        log.step("port_bound");
    }
    let mut names: Vec<String> = std::fs::read_dir(folder.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["serve.log", "serve.log.1", "serve.log.2"]);
    for name in names {
        assert!(folder.path().join(name).metadata().unwrap().len() <= 400);
    }
}

/// The reading end stays open and nothing is read, so the pipe fills.
#[test]
fn a_pipe_nobody_reads_stalls_no_caller_and_the_file_stays_whole() {
    const LINES: u64 = 20_000;
    let folder = tempfile::tempdir().unwrap();
    let (unread, pipe) = std::io::pipe().unwrap();
    let log = Log::with_echo(folder.path(), 100_000_000, true, Box::new(pipe)).unwrap();
    let (done, wait) = std::sync::mpsc::channel();
    let writer = std::thread::spawn(move || {
        for _ in 0..LINES {
            log.step("port_bound");
        }
        done.send(log.dropped()).unwrap();
        log
    });
    let dropped = wait.recv_timeout(Duration::from_secs(20));
    // Lets a writer that does wait go on, so that the test ends.
    drop(unread);
    let _log = writer.join().unwrap();
    let dropped = dropped.expect("writing the log waited for the pipe");
    assert!(dropped > 0 && dropped < LINES, "{dropped}");
    let written = lines(folder.path());
    let of = |event| written.iter().filter(|line| line["event"] == event).count() as u64;
    assert_eq!((of("step"), of("stderr_lines_dropped")), (LINES, 1));
}

#[cfg(unix)]
#[test]
fn the_log_is_readable_by_its_user_only() {
    use std::os::unix::fs::PermissionsExt;
    let folder = tempfile::tempdir().unwrap();
    Log::open(folder.path(), 400, false)
        .unwrap()
        .serve_started(8421, true);
    let mode = folder
        .path()
        .join("serve.log")
        .metadata()
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

/// Takes its time, as a pipe read slowly does. It waits once only: a wait for
/// each line can add up to more than the log's own limit on a slow computer.
struct Slow(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Slow {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let first = self.0.lock().unwrap().is_empty();
        if first {
            sleep(Duration::from_millis(20));
        }
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn lines_for_standard_error_are_written_before_the_log_goes() {
    let folder = tempfile::tempdir().unwrap();
    let written = std::sync::Arc::default();
    let echo = Box::new(Slow(std::sync::Arc::clone(&written)));
    let log = Log::with_echo(folder.path(), 1_000_000, true, echo).unwrap();
    for _ in 0..30 {
        log.step("port_bound");
    }
    drop(log);
    let text = String::from_utf8(written.lock().unwrap().clone()).unwrap();
    let lines = text.lines().count();
    assert_eq!(lines, 30);
}

#[test]
fn a_pipe_nobody_reads_does_not_hold_the_end() {
    let folder = tempfile::tempdir().unwrap();
    let (_unread, pipe) = std::io::pipe().unwrap();
    let log = Log::with_echo(folder.path(), 100_000_000, true, Box::new(pipe)).unwrap();
    for _ in 0..5_000 {
        log.step("port_bound");
    }
    let asked = std::time::Instant::now();
    drop(log);
    assert!(
        asked.elapsed() < Duration::from_secs(5),
        "{:?}",
        asked.elapsed()
    );
}
