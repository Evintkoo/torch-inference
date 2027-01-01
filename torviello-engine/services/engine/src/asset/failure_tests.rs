// Copyright (c) 2026 Torviello.
//! What the store says when a file cannot be locked, cleared or given back, and
//! that the failure loses no file.
use std::path::Path;

use super::{clear_parts, copy_to_free_name};
use crate::asset::{AssetStore, IMPORT_DIR, STAGING_DIR};
use crate::model::sha256_hex;
use crate::runtime::test_support::{capture, scratch};

fn told(events: &[serde_json::Value], event: &str) -> usize {
    let said = |line: &&serde_json::Value| line["fields"]["event"] == event;
    events.iter().filter(said).count()
}

fn store(dir: &Path) -> AssetStore {
    AssetStore::new(dir, 1024).expect("store")
}

#[test]
fn a_lock_file_that_cannot_be_opened_is_said() {
    let dir = scratch("claim-refused");
    let store = store(&dir);
    std::fs::create_dir(store.root().join(STAGING_DIR).join(".owners")).expect("in the way");
    let ((), events) = capture(|| store.claim_staging());
    assert_eq!(told(&events, "staging_not_claimed"), 1, "{events:?}");
}

#[test]
fn what_cannot_be_cleared_or_given_back_is_kept_and_said() {
    let dir = scratch("clear-refused");
    let staging = dir.join("staging");
    // A folder is no file to remove, and the import folder is not there.
    std::fs::create_dir_all(staging.join("left.part")).expect("folder");
    let held = staging.join("import-1~m.bin.part");
    std::fs::write(&held, b"bytes").expect("held");
    let ((), events) = capture(|| {
        clear_parts(&staging, &dir.join("gone"));
        clear_parts(&dir.join("gone"), &dir);
    });
    assert_eq!(told(&events, "staging_leftover_kept"), 1, "{events:?}");
    assert_eq!(told(&events, "staging_import_kept"), 1, "{events:?}");
    assert_eq!(std::fs::read(held).expect("kept"), b"bytes");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_copy_that_fails_leaves_no_file_of_its_own() {
    let dir = scratch("copy-refused");
    let name = dir.join("copy");
    assert!(copy_to_free_name(&dir, &name).is_err());
    assert!(!name.exists() && dir.is_dir());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_import_that_cannot_go_back_is_said() {
    let dir = scratch("return-refused");
    let store = store(&dir);
    let import = store.root().join(IMPORT_DIR);
    store.prepare_import_dir().expect("import dir");
    std::fs::write(import.join("m.bin"), b"bytes").expect("offer");
    let held = store
        .check_import("m.bin", "m", &sha256_hex(b"bytes"))
        .expect("taken");
    std::fs::remove_dir(&import).expect("remove");
    std::fs::write(&import, b"in the way").expect("blocker");
    let ((), events) = capture(|| drop(held));
    assert_eq!(told(&events, "import_not_returned"), 1, "{events:?}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_model_folder_that_cannot_be_removed_is_said() {
    let dir = scratch("remove-refused");
    let store = store(&dir);
    std::fs::write(store.root().join("m"), b"no folder").expect("file");
    let (removed, events) = capture(|| store.remove_model("m"));
    assert!(removed.is_err());
    assert_eq!(told(&events, "model_files_not_removed"), 1, "{events:?}");
    let _ = std::fs::remove_dir_all(dir);
}
