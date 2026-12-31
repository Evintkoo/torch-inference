// Copyright (c) 2026 Torviello.
//! How much memory and disk there is, asked of the system.

use std::path::Path;
use std::time::Duration;

use tokio::process::Command;
use tokio::sync::OnceCell;
use tokio::time::timeout;

/// How long a program of the system may take; a mount that hangs stops `df`.
const ANSWER_LIMIT: Duration = Duration::from_secs(2);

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

/// The memory the computer has, asked once: it does not change while Serve runs.
async fn total_bytes() -> Option<u64> {
    static TOTAL: OnceCell<u64> = OnceCell::const_new();
    let asked = TOTAL.get_or_try_init(|| async {
        let shown = run("sysctl", &["-n", "hw.memsize"]).await;
        shown.and_then(|total| total.trim().parse().ok()).ok_or(())
    });
    asked.await.ok().copied()
}

/// The memory the computer has, and what of it can be used now. Not known on
/// Windows.
pub async fn computer_bytes() -> (Option<u64>, Option<u64>) {
    if cfg!(target_os = "linux") {
        let Ok(all) = tokio::fs::read_to_string("/proc/meminfo").await else {
            return (None, None);
        };
        let of = |name| all.lines().find_map(|line| line.strip_prefix(name));
        (
            of("MemTotal:").and_then(kilobytes),
            of("MemAvailable:").and_then(kilobytes),
        )
    } else if cfg!(target_os = "macos") {
        let (total, free) = tokio::join!(total_bytes(), run("vm_stat", &[]));
        (total, free.as_deref().and_then(reclaimable))
    } else {
        (None, None)
    }
}

/// The pages `vm_stat` counts as free or given up when asked, in bytes.
#[must_use]
pub fn reclaimable(vm_stat: &str) -> Option<u64> {
    let size = vm_stat.split_once("page size of ")?.1;
    let size: u64 = size.split_whitespace().next()?.parse().ok()?;
    let mut pages = 0_u64;
    for name in ["Pages free:", "Pages inactive:", "Pages speculative:"] {
        let count = vm_stat.lines().find_map(|line| line.strip_prefix(name))?;
        pages = pages.checked_add(count.trim().trim_end_matches('.').parse().ok()?)?;
    }
    pages.checked_mul(size)
}

/// The room left where `folder` is. Not known on Windows.
pub async fn disk_free_bytes(folder: &Path) -> Option<u64> {
    if cfg!(windows) {
        return None;
    }
    let shown = run("df", &["-Pk", folder.to_str()?]).await?;
    // Read from the end of the line: a volume's name may hold spaces.
    let line = shown.lines().nth(1)?;
    let percent = line
        .split_whitespace()
        .position(|word| word.ends_with('%'))?;
    kilobytes(line.split_whitespace().nth(percent.checked_sub(1)?)?)
}

async fn run(program: &str, arguments: &[&str]) -> Option<String> {
    let mut command = Command::new(program);
    command
        .args(arguments)
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true);
    let output = timeout(ANSWER_LIMIT, command.output()).await.ok()?.ok()?;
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
