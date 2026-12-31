// Copyright (c) 2026 Torviello.
//! What happens to an imported file while it is being checked.
use std::io::Write as _;

use super::{copy_to_free_name, open_owners};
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

/// Every file of the import folder, by name.
fn import_folder(store: &AssetStore) -> Vec<(String, Vec<u8>)> {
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

/// `m.bin` holds the newer bytes and a `recovered-` file the older ones.
fn assert_both_survive(store: &AssetStore, older: &[u8], newer: &[u8]) {
    let held = import_folder(store);
    assert_eq!(held.len(), 2, "{held:?}");
    assert_eq!(held[0], ("m.bin".to_owned(), newer.to_vec()));
    assert!(held[1].0.starts_with("recovered-"), "{held:?}");
    assert_eq!(
        std::path::Path::new(&held[1].0).extension(),
        Some("bin".as_ref())
    );
    assert_eq!(held[1].1, older);
    assert_eq!(parts(store.root()), 0);
}

#[test]
fn a_refused_file_and_a_newer_one_of_the_same_name_both_survive() {
    let (store, dir) = offered("import-newer", b"wrong", 64);
    let name = store.root().join(IMPORT_DIR).join("m.bin");
    let answer = store.check_import_between("m.bin", "m", &sha256_hex(b"right"), |_| {
        std::fs::write(&name, b"right").expect("newer file");
    });
    assert!(matches!(answer.map(|_| ()), Err(AppError::Refused(_))));
    assert_both_survive(&store, b"wrong", b"right");
    let _ = std::fs::remove_dir_all(dir);
}

/// As when the user file cannot be written after the model was installed.
#[test]
fn an_installed_import_that_is_given_up_survives_beside_a_newer_one() {
    let (store, dir) = offered("import-newer-installed", b"first", 64);
    let name = store.root().join(IMPORT_DIR).join("m.bin");
    let mut import = store
        .check_import("m.bin", "m", &sha256_hex(b"first"))
        .expect("check");
    store.activate_import(&mut import, "m").expect("install");
    std::fs::write(&name, b"newer").expect("newer file");
    drop(import);
    assert_both_survive(&store, b"first", b"newer");
    assert!(!store.root().join("m").exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_owner_lock_file_is_open_for_reading_and_writing() {
    use std::io::Read as _;
    let dir = scratch("owners-mode");
    let mut lock = open_owners(&dir.join(".owners")).expect("open");
    lock.write_all(b"x").expect("writable");
    lock.read_exact(&mut []).expect("empty read");
    assert!(lock.read(&mut [0_u8; 1]).is_ok(), "readable");
    let _ = std::fs::remove_dir_all(dir);
}

/// A directory where the manifest is written makes that write fail.
fn block_the_manifest(store: &AssetStore, id: &str) {
    let blocked = store.root().join(id).join("manifest.json.tmp");
    std::fs::create_dir_all(blocked).expect("blocker");
}

fn staged(store: &AssetStore, bytes: &[u8]) -> std::path::PathBuf {
    let path = store.staging_path("download").expect("path");
    std::fs::write(&path, bytes).expect("staged");
    path
}

#[test]
fn a_download_that_cannot_be_completed_leaves_no_model_file() {
    let (store, dir) = offered("install-fails", b"first", 64);
    block_the_manifest(&store, "m");
    let path = staged(&store, b"new model");
    store
        .install(&path, "m", (sha256_hex(b"new model"), 9))
        .expect_err("no manifest");
    assert!(!store.root().join("m").join(ASSET_FILE).exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_failed_install_keeps_the_file_of_a_model_that_was_installed() {
    let (store, dir) = offered("install-over", b"first", 64);
    let digest = sha256_hex(b"model");
    store
        .install(&staged(&store, b"model"), "m", (digest.clone(), 5))
        .expect("installed");
    block_the_manifest(&store, "m");
    store
        .install(&staged(&store, b"model"), "m", (digest, 5))
        .expect_err("no manifest");
    let asset = store.root().join("m").join(ASSET_FILE);
    assert_eq!(std::fs::read(asset).expect("kept"), b"model");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_import_that_cannot_be_completed_goes_back() {
    let (store, dir) = offered("import-fails", b"only copy", 64);
    block_the_manifest(&store, "m");
    let mut import = store
        .check_import("m.bin", "m", &sha256_hex(b"only copy"))
        .expect("check");
    store
        .activate_import(&mut import, "m")
        .expect_err("no manifest");
    drop(import);
    assert_eq!(
        import_folder(&store),
        [("m.bin".to_owned(), b"only copy".to_vec())]
    );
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

/// A model folder may be shared: a link planted where the manifest is written
/// first leads nowhere.
#[cfg(unix)]
#[test]
fn the_manifest_is_never_written_through_a_link() {
    let (store, dir) = offered("import-linked", b"checked", 64);
    let theirs = dir.join("theirs");
    std::fs::write(&theirs, b"keep me").expect("theirs");
    std::fs::create_dir_all(store.root().join("m")).expect("model dir");
    let planted = store.root().join("m").join("manifest.json.tmp");
    std::os::unix::fs::symlink(&theirs, planted).expect("link");
    let mut import = store
        .check_import("m.bin", "m", &sha256_hex(b"checked"))
        .expect("check");
    store.activate_import(&mut import, "m").expect("activate");
    import.keep();
    assert_eq!(std::fs::read(&theirs).expect("theirs"), b"keep me");
    assert!(store.is_ready("m"));
    let _ = std::fs::remove_dir_all(dir);
}
