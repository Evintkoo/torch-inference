// Copyright (c) 2026 Torviello.
//! Stop an engine child process the way an operator does: SIGTERM, then wait
//! for the graceful shutdown. A process ended with SIGKILL never runs its exit
//! handlers, so a coverage build loses every line it executed; a SIGTERM stop
//! lets the profile flush. Falls back to SIGKILL after `GRACE`.

use std::process::Child;
use std::time::{Duration, Instant};

const GRACE: Duration = Duration::from_secs(10);

/// Send SIGTERM, wait up to `GRACE` for exit, then SIGKILL and reap.
pub fn stop(child: &mut Child) {
    if matches!(child.try_wait(), Ok(Some(_))) {
        return;
    }
    #[cfg(unix)]
    {
        let terminated = std::process::Command::new("kill")
            .args(["-TERM", &child.id().to_string()])
            .status()
            .is_ok_and(|status| status.success());
        if terminated {
            let deadline = Instant::now() + GRACE;
            while Instant::now() < deadline {
                if matches!(child.try_wait(), Ok(Some(_))) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}
