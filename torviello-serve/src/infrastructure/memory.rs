// Copyright (c) 2026 Torviello.
//! How much memory a process holds, asked of the system.

use tokio::process::Command;

/// `None` where it cannot be told.
pub async fn resident_bytes(pid: u32) -> Option<u64> {
    let pid = pid.to_string();
    if cfg!(target_os = "linux") {
        let status = tokio::fs::read_to_string(format!("/proc/{pid}/status"))
            .await
            .ok()?;
        let line = status
            .lines()
            .find_map(|line| line.strip_prefix("VmRSS:"))?;
        kilobytes(line)
    } else if cfg!(windows) {
        let filter = format!("PID eq {pid}");
        let shown = run("tasklist", &["/FI", &filter, "/FO", "CSV", "/NH"]).await?;
        // The last field, as "12,345 K", with the separator of the system.
        kilobytes(shown.trim().rsplit("\",\"").next()?)
    } else {
        kilobytes(&run("ps", &["-o", "rss=", "-p", &pid]).await?)
    }
}

async fn run(program: &str, arguments: &[&str]) -> Option<String> {
    let mut command = Command::new(program);
    command.args(arguments).stdin(std::process::Stdio::null());
    let output = command.output().await.ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The digits of a count of kilobytes, as bytes.
#[must_use]
pub fn kilobytes(text: &str) -> Option<u64> {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    digits.parse::<u64>().ok()?.checked_mul(1024)
}
