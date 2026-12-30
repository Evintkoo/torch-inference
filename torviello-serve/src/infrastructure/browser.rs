// Copyright (c) 2026 Torviello.
//! Shows Serve's page with the system's own command.

use std::process::{Command, Stdio};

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

/// Runs the command and waits for it. `false` when nothing was opened.
#[must_use]
pub fn open(url: &str) -> bool {
    let (program, arguments) = command(std::env::consts::OS, url);
    let mut command = Command::new(program);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command.status().is_ok_and(|status| status.success())
}
