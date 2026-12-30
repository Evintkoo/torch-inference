// Copyright (c) 2026 Torviello.
//! What happens to an imported file while it is being checked.
use std::io::Write as _;

use super::copy_to_free_name;
use crate::asset::{ASSET_FILE, AssetStore, IMPORT_DIR, STAGING_DIR};
use crate::error::AppError;
use crate::model::sha256_hex;
use crate::runtime::test_support::scratch;

fn offered(name: &str, bytes: &[u8], max: u64) -> (AssetStore, std::path::PathBuf) {
    let dir = scratch(name);
    let store = AssetStore::new(&dir, max).expect("store");
    store.prepare_import_dir().expect("import dir");
    std::fs::write(store.root().join(IMPORT_DIR).join("m.bin"), bytes).expect("offer");
    (store, dir)
}

#[test]
fn a_file_that_grows_past_the_limit_is_refused_and_put_back() {
    let (store, dir) = offered("import-grows", b"1234", 4);
    let grown = sha256_hex(b"12345678");
    let answer = store.check_import_between("m.bin", "m", &grown, |held| {
        let mut file = std::fs::File::options()
            .append(true)
            .open(held)
            .expect("open");
        file.write_all(b"5678").expect("grow");
    });
    assert!(matches!(answer.map(|_| ()), Err(AppError::ModelTooLarge)));
    let back = std::fs::read(store.root().join(IMPORT_DIR).join("m.bin")).expect("back");
    assert_eq!(back, b"12345678");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn what_takes_the_name_during_the_check_is_neither_installed_nor_touched() {
    let (store, dir) = offered("import-swap", b"checked", 64);
    let name = store.root().join(IMPORT_DIR).join("m.bin");
    let mut import = store
        .check_import_between("m.bin", "m", &sha256_hex(b"checked"), |_| {
            let other = name.with_extension("new");
            std::fs::write(&other, b"swapped").expect("other");
            std::fs::rename(other, &name).expect("swap");
        })
        .expect("the file that was there is the one checked");
    store.activate_import(&mut import, "m").expect("activate");
    import.keep();
    let installed = std::fs::read(store.root().join("m").join(ASSET_FILE)).expect("asset");
    assert_eq!(installed, b"checked");
    assert_eq!(std::fs::read(&name).expect("new file"), b"swapped");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_import_that_is_not_kept_goes_back() {
    let (store, dir) = offered("import-dropped", b"checked", 64);
    let name = store.root().join(IMPORT_DIR).join("m.bin");
    for activate in [false, true] {
        let mut import = store
            .check_import("m.bin", "m", &sha256_hex(b"checked"))
            .expect("check");
        if activate {
            store.activate_import(&mut import, "m").expect("activate");
        }
        drop(import);
        assert_eq!(std::fs::read(&name).expect("back"), b"checked");
        assert!(!store.root().join("m").exists());
        assert!(!store.is_ready("m"));
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_refused_file_never_replaces_a_newer_one_of_the_same_name() {
    let (store, dir) = offered("import-newer", b"wrong", 64);
    let name = store.root().join(IMPORT_DIR).join("m.bin");
    let answer = store.check_import_between("m.bin", "m", &sha256_hex(b"right"), |_| {
        std::fs::write(&name, b"right").expect("newer file");
    });
    assert!(matches!(answer.map(|_| ()), Err(AppError::Refused(_))));
    assert_eq!(std::fs::read(&name).expect("newer file"), b"right");
    let staging = std::fs::read_dir(store.root().join(STAGING_DIR)).expect("staging");
    assert_eq!(staging.count(), 0, "the refused file is gone");
    let _ = std::fs::remove_dir_all(dir);
}

/// For file systems without hard links, such as exFAT.
#[test]
fn the_copy_that_stands_in_for_a_hard_link_takes_only_a_free_name() {
    let dir = scratch("import-copy");
    let (held, name) = (dir.join("held"), dir.join("name"));
    std::fs::write(&held, b"held").expect("held");
    copy_to_free_name(&held, &name).expect("free");
    assert_eq!(std::fs::read(&name).expect("copied"), b"held");
    assert!(!held.exists());
    std::fs::write(&held, b"other").expect("held again");
    let taken = copy_to_free_name(&held, &name).expect_err("taken");
    assert_eq!(taken.kind(), std::io::ErrorKind::AlreadyExists);
    assert_eq!(std::fs::read(&name).expect("untouched"), b"held");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn what_an_earlier_run_left_in_staging_is_removed() {
    let dir = scratch("staging-left");
    let staging = dir.join(STAGING_DIR);
    AssetStore::new(&dir, 64).expect("store");
    for name in ["task.part", "import-abc.part", "note.txt"] {
        std::fs::write(staging.join(name), b"left").expect("left");
    }
    let store = AssetStore::new(&dir, 64).expect("next start");
    store.claim_staging();
    assert!(!staging.join("task.part").exists());
    assert!(!staging.join("import-abc.part").exists());
    assert!(staging.join("note.txt").exists(), "not the engine's file");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_second_engine_on_the_folder_leaves_the_first_ones_staging_alone() {
    let dir = scratch("staging-shared");
    let first = AssetStore::new(&dir, 64).expect("first");
    first.claim_staging();
    let running = first.staging_path("running").expect("path");
    std::fs::write(&running, b"half").expect("half");
    let second = AssetStore::new(&dir, 64).expect("second");
    second.claim_staging();
    assert!(running.exists());
    // The second one still counts after the first is gone.
    drop(first);
    let third = AssetStore::new(&dir, 64).expect("third");
    third.claim_staging();
    assert!(running.exists());
    drop((second, third));
    AssetStore::new(&dir, 64).expect("alone").claim_staging();
    assert!(!running.exists());
    let _ = std::fs::remove_dir_all(dir);
}
