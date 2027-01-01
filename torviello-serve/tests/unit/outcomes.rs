// Copyright (c) 2026 Torviello.

use std::path::Path;

use torviello_serve::domain::outcomes::Outcomes;

/// Only what had not ended, and is not on disk, was lost with the engine.
#[test]
fn a_download_is_lost_with_the_engine_only_while_it_was_under_way() {
    let folder = Path::new("models");
    let mut outcomes = Outcomes::default();
    for id in ["running", "done", "cancelled"] {
        assert!(outcomes.download_started(id, folder));
    }
    assert!(!outcomes.download_started("running", folder));
    outcomes.download_over("cancelled");
    let lost = outcomes.engine_gone(|at, id| at == folder && id == "done");
    assert_eq!(lost, ["running"]);
    assert!(outcomes.interrupted("running"));
    assert!(!outcomes.interrupted("done") && !outcomes.interrupted("cancelled"));
    // The next engine that goes has nothing more to lose.
    assert_eq!(outcomes.engine_gone(|_, _| false), [""; 0]);
    assert!(outcomes.interrupted("running"));
    // Asked for again, it is under way and no longer lost.
    outcomes.download_started("running", folder);
    assert!(!outcomes.interrupted("running"));
}

#[test]
fn why_a_load_failed_is_forgotten_with_the_engine_that_said_it() {
    let mut outcomes = Outcomes::default();
    outcomes.load_failed("own", "model.not_ready");
    assert_eq!(outcomes.load_error("own"), Some("model.not_ready"));
    outcomes.engine_gone(|_, _| false);
    assert_eq!(outcomes.load_error("own"), None);
}
