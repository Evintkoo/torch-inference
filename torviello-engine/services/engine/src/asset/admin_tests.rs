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
    for name in ["task.part", "note.txt"] {
        std::fs::write(staging.join(name), b"left").expect("left");
    }
    let store = AssetStore::new(&dir, 64).expect("next start");
    store.claim_staging();
    assert!(!staging.join("task.part").exists());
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

/// Take `import/<name>` for its check and stop as a killed process would:
/// nothing puts the file back.
fn crash_during_check(store: &AssetStore, name: &str, bytes: &[u8]) {
    std::fs::write(store.root().join(IMPORT_DIR).join(name), bytes).expect("offer");
    let import = store
        .check_import(name, "m", &sha256_hex(bytes))
        .expect("check");
    std::mem::forget(import);
}

/// The next start of an engine on `dir`, and what its import folder then holds.
fn restart(dir: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    let store = AssetStore::new(dir, 64).expect("next start");
    store.prepare_import_dir().expect("import dir");
    store.claim_staging();
    let mut held: Vec<_> = std::fs::read_dir(store.root().join(IMPORT_DIR))
        .expect("import dir")
        .flatten()
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            (name, std::fs::read(entry.path()).expect("bytes"))
        })
        .collect();
    held.sort();
    held
}

fn parts(dir: &std::path::Path) -> usize {
    std::fs::read_dir(dir.join(STAGING_DIR))
        .expect("staging")
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "part"))
        .count()
}

#[test]
fn a_file_whose_check_was_cut_short_is_back_under_its_name_at_the_next_start() {
    let (store, dir) = offered("import-crash", b"first", 64);
    crash_during_check(&store, "My model (v2).onnx", b"only copy");
    drop(store);
    let held = restart(&dir);
    assert!(
        held.contains(&("My model (v2).onnx".to_owned(), b"only copy".to_vec())),
        "{held:?}"
    );
    assert_eq!(parts(&dir), 0);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_newer_file_of_the_same_name_stays_beside_the_recovered_one() {
    let (store, dir) = offered("import-crash-newer", b"newer", 64);
    let name = store.root().join(IMPORT_DIR).join("m.bin");
    crash_during_check(&store, "m.bin", b"older");
    std::fs::write(&name, b"newer").expect("newer");
    drop(store);
    let held = restart(&dir);
    assert_eq!(held.len(), 2, "{held:?}");
    assert_eq!(held[0], ("m.bin".to_owned(), b"newer".to_vec()));
    assert!(held[1].0.starts_with("recovered-"), "{held:?}");
    assert_eq!(
        std::path::Path::new(&held[1].0).extension(),
        name.extension()
    );
    assert_eq!(held[1].1, b"older");
    let _ = std::fs::remove_dir_all(dir);
}

/// A name too long to be carried in the staging name is given a new one.
#[test]
fn a_file_with_a_very_long_name_comes_back_under_a_clear_one() {
    let (store, dir) = offered("import-crash-long", b"first", 64);
    std::fs::remove_file(store.root().join(IMPORT_DIR).join("m.bin")).expect("clear");
    crash_during_check(&store, &format!("{}.onnx", "n".repeat(245)), b"long");
    drop(store);
    let held = restart(&dir);
    assert_eq!(held.len(), 1, "{held:?}");
    assert!(held[0].0.starts_with("recovered-"), "{held:?}");
    assert_eq!(held[0].1, b"long");
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_moved_back_is_kept_and_the_start_goes_on() {
    use std::os::unix::fs::PermissionsExt as _;
    let (store, dir) = offered("import-crash-locked", b"first", 64);
    let import = store.root().join(IMPORT_DIR);
    crash_during_check(&store, "kept.bin", b"kept");
    drop(store);
    let mode = |mode| {
        std::fs::set_permissions(&import, std::fs::Permissions::from_mode(mode)).expect("mode");
    };
    mode(0o555);
    let ((), events) = crate::runtime::test_support::capture(|| {
        restart(&dir);
    });
    mode(0o755);
    let kept: Vec<_> = events
        .iter()
        .filter(|line| line["fields"]["event"] == "staging_import_kept")
        .collect();
    assert_eq!(kept.len(), 1, "{events:?}");
    assert!(!kept[0].to_string().contains("kept.bin"), "no file name");
    assert_eq!(parts(&dir), 1);
    // And it comes back once the folder can be written.
    assert!(restart(&dir).contains(&("kept.bin".to_owned(), b"kept".to_vec())));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_second_engine_leaves_a_file_the_first_one_is_checking() {
    let (store, dir) = offered("import-checking", b"checking", 64);
    store.claim_staging();
    let name = store.root().join(IMPORT_DIR).join("m.bin");
    let mut import = store
        .check_import_between("m.bin", "m", &sha256_hex(b"checking"), |held| {
            let second = AssetStore::new(&dir, 64).expect("second");
            second.claim_staging();
            assert!(held.exists(), "still being checked");
            assert!(!name.exists());
        })
        .expect("check");
    store.activate_import(&mut import, "m").expect("install");
    import.keep();
    assert!(store.is_ready("m"));
    let _ = std::fs::remove_dir_all(dir);
}
