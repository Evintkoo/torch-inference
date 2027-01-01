// Copyright (c) 2026 Torviello.
//! The user file at start, and the registry without one.
use std::path::Path;

use crate::error::AppError;
use crate::model::{ModelRegistry, Origin};
use crate::registration::{Registered, SharedRegistry, USER_FILE};
use crate::runtime::test_support::{capture, record, scratch};

fn entry(id: &str, source: &str) -> String {
    format!(
        "[[models]]\nid = \"{id}\"\nversion = \"1.0.0\"\ncontent_hash = \"sha256:{}\"\n\
         source_url = \"{source}\"\n",
        "0".repeat(64)
    )
}

fn open(dir: &Path) -> Result<SharedRegistry, AppError> {
    SharedRegistry::open(&dir.join("registry.toml"), dir)
}

#[test]
fn an_unreadable_user_file_stops_the_start() {
    let dir = scratch("user-file");
    std::fs::write(
        dir.join("registry.toml"),
        entry("shipped", "https://models.example/a"),
    )
    .expect("shipped");
    assert_eq!(open(&dir).expect("none yet").snapshot().all().len(), 1);
    for (text, event) in [
        ("[[models]]\nid =", "registry_unreadable"),
        (
            &entry("mine", "https://models.example/a"),
            "registry_entry_refused",
        ),
    ] {
        std::fs::write(dir.join(USER_FILE), text).expect("user file");
        let (answer, events) = capture(|| open(&dir).map(|_| ()));
        assert!(matches!(answer, Err(AppError::InvalidInput)));
        assert_eq!(events[0]["fields"]["event"], event, "{events:?}");
    }
    std::fs::remove_file(dir.join(USER_FILE)).expect("remove");
    std::fs::create_dir(dir.join(USER_FILE)).expect("folder");
    let (answer, events) = capture(|| open(&dir).map(|_| ()));
    assert!(matches!(answer, Err(AppError::InvalidInput)));
    assert_eq!(events[0]["fields"]["event"], "registry_unreadable");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_shipped_id_wins_over_a_users_and_the_users_entry_is_kept() {
    let dir = scratch("shadow");
    std::fs::write(
        dir.join("registry.toml"),
        entry("taken", "https://models.example/a"),
    )
    .expect("shipped");
    std::fs::write(dir.join(USER_FILE), entry("taken", "")).expect("user");
    let (registry, events) = capture(|| open(&dir).expect("open"));
    assert_eq!(events[0]["fields"]["event"], "registry_entry_shadowed");
    assert_eq!(registry.snapshot().all().len(), 1);
    let kept = &registry.snapshot();
    assert!(
        kept.find("taken")
            .expect("shipped")
            .source_url
            .starts_with("https")
    );

    let mut added = record("added", "onnx", "tensor", &[]);
    added.source_url.clear();
    added.image_mean = vec![0.485, 0.456, 0.406];
    added.image_std = vec![0.229, 0.224, 0.225];
    let before = registry.snapshot();
    registry.register(added.clone()).expect("register");
    assert_eq!(before.all().len(), 1, "a snapshot does not change");
    registry.remove("taken").expect("a shipped entry stays");
    assert_eq!(registry.snapshot().all().len(), 2);

    let saved = ModelRegistry::read(&dir.join(USER_FILE), Origin::User).expect("saved");
    assert_eq!(saved.all().len(), 2);
    assert_eq!(saved.find("added"), Some(&added), "every key round-trips");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_registry_without_a_user_file_refuses_changes() {
    let registry = SharedRegistry::from(ModelRegistry::default());
    let mut added = record("added", "onnx", "tensor", &[]);
    added.source_url.clear();
    assert!(matches!(registry.register(added), Err(AppError::Internal)));
    assert!(matches!(
        registry.remove("added"),
        Err(AppError::ModelNotFound)
    ));
}

/// A model folder may be shared: a link planted where the user file is written
/// first leads nowhere.
#[cfg(unix)]
#[test]
fn the_user_file_is_never_written_through_a_link() {
    let dir = scratch("linked-user-file");
    std::fs::write(dir.join("registry.toml"), "models = []").expect("shipped");
    let theirs = dir.join("theirs");
    std::fs::write(&theirs, "keep me").expect("theirs");
    let planted = dir.join(format!("{USER_FILE}.tmp"));
    std::os::unix::fs::symlink(&theirs, planted).expect("link");
    let registry = open(&dir).expect("open");
    let mut added = record("added", "onnx", "tensor", &[]);
    added.source_url.clear();
    registry.register(added).expect("register");
    assert_eq!(std::fs::read_to_string(&theirs).expect("theirs"), "keep me");
    let saved = ModelRegistry::read(&dir.join(USER_FILE), Origin::User).expect("saved");
    assert_eq!(saved.all().len(), 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_same_entry_twice_changes_nothing_and_an_unwritable_file_is_said() {
    let dir = scratch("twice");
    std::fs::write(dir.join("registry.toml"), "models = []").expect("shipped");
    let registry = open(&dir).expect("open");
    let mut added = record("added", "onnx", "tensor", &[]);
    added.source_url.clear();
    assert_eq!(
        registry.register(added.clone()).expect("new"),
        Registered::Added
    );
    let again = registry.register(added.clone()).expect("same");
    assert_eq!(again, Registered::Unchanged);
    // A folder stands where the file is written first.
    std::fs::create_dir(dir.join(format!("{USER_FILE}.tmp"))).expect("in the way");
    added.id = "other".to_owned();
    let (refused, events) = capture(|| registry.register(added).map(|_| ()));
    assert!(matches!(refused, Err(AppError::Internal)), "{refused:?}");
    assert_eq!(events[0]["fields"]["event"], "user_registry_unwritable");
    assert_eq!(registry.snapshot().all().len(), 1, "nothing changed");
    let _ = std::fs::remove_dir_all(dir);
}
