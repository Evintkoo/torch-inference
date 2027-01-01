// Copyright (c) 2026 Torviello.
//! Shows Serve's page with the system's own command.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The program and arguments that open `url`; `os` is a value of
/// [`std::env::consts::OS`].
#[must_use]
pub fn command(os: &str, url: &str) -> (&'static str, Vec<String>) {
    match os {
        "macos" => ("open", vec![url.into()]),
        // `start` takes its first quoted argument as a window title.
        "windows" => ("cmd", ["/c", "start", "", url].map(String::from).to_vec()),
        _ => ("xdg-open", vec![url.into()]),
    }
}

/// Runs the system's command. `false` when nothing was opened.
#[must_use]
pub fn open(url: &str) -> bool {
    let (program, arguments) = command(std::env::consts::OS, url);
    run(program, &arguments)
}

/// Waits a second for a failure to show; a command still running then, as
/// `xdg-open` may be for as long as the browser, is left to run.
#[must_use]
pub fn run(program: &str, arguments: &[String]) -> bool {
    let mut command = Command::new(program);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // A Ctrl-C at the terminal ends Serve, not the browser opened here.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let Ok(mut child) = command.spawn() else {
        return false;
    };
    let until = Instant::now() + Duration::from_secs(1);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(20)),
            Ok(None) => return true,
            Err(_) => return false,
        }
    }
}
