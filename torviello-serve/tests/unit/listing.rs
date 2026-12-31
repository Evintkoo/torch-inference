// Copyright (c) 2026 Torviello.

use serde_json::json;
use torviello_serve::domain::listing::state;

#[test]
fn what_the_engine_says_becomes_one_state() {
    let cases = [
        (false, "absent", "unloaded", "absent"),
        (false, "queued", "unloaded", "downloading"),
        (false, "downloading", "unloaded", "downloading"),
        (false, "verifying", "unloaded", "downloading"),
        (false, "extracting", "unloaded", "downloading"),
        (false, "failed", "unloaded", "failed"),
        (false, "cancelled", "unloaded", "absent"),
        // A job that ended well, and files that were deleted since.
        (false, "ready", "unloaded", "absent"),
        (true, "ready", "unloaded", "ready"),
        (true, "ready", "queued", "loading"),
        (true, "ready", "loading", "loading"),
        (true, "ready", "ready", "loaded"),
        (true, "ready", "draining", "loading"),
        (true, "ready", "failed", "failed"),
    ];
    for (there, download, load, shown) in cases {
        let summary =
            json!({"locally_available": there, "download_state": download, "load_state": load});
        assert_eq!(state(&summary), shown, "{summary}");
    }
}
