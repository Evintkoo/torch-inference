// Copyright (c) 2026 Torviello.
//! Unit tests for `asset`: the original store tests, then confinement and failure
//! paths on a real temp root.

use std::path::{Path, PathBuf};

use super::{
    ASSET_FILE, AssetStore, MANIFEST_FILE, STAGING_DIR, digest_file, ensure_child,
    ensure_contained, reject_symlink_components, valid_digest, write_bounded,
};
use crate::error::AppError;

#[test]
fn rejects_traversal_and_absolute_paths() {
    let root = tempdir();
    let store = AssetStore::new(&root, 1_024).expect("store");
    assert!(matches!(
        store.copy_local_to_staging("../escape", "task-1"),
        Err(AppError::PathOutsideRoot)
    ));
    assert!(matches!(
        store.copy_local_to_staging("/etc/passwd", "task-1"),
        Err(AppError::PathOutsideRoot)
    ));
}

#[test]
fn rejects_unknown_manifest_and_short_digest() {
    let root = tempdir();
    let store = AssetStore::new(&root, 1_024).expect("store");
    assert!(!store.is_ready("engine-demo-classifier"));
    assert!(!valid_digest("sha256:abc"));
}

#[test]
fn digest_is_stable_for_the_same_bytes() {
    let root = tempdir();
    let path = root.join("fixture.bin");
    std::fs::write(&path, b"fixture").expect("write");
    let first = digest_file(&path).expect("digest");
    let second = digest_file(&path).expect("digest");
    assert_eq!(first, second);
    assert_eq!(first.1, 7);
}

#[test]
fn local_sources_require_regular_files_within_bounds() {
    let root = tempdir();
    let store = AssetStore::new(&root, 4).expect("store");
    std::fs::create_dir_all(root.join("directory")).expect("dir");
    assert!(matches!(
        store.validate_local_source("directory"),
        Err(AppError::InvalidSource)
    ));
    std::fs::write(root.join("large.bin"), b"too large").expect("write");
    assert!(matches!(
        store.validate_local_source("large.bin"),
        Err(AppError::ModelTooLarge)
    ));
    assert!(matches!(
        store.copy_local_to_staging("missing.bin", "task-1"),
        Err(AppError::InvalidSource)
    ));
    assert!(matches!(
        store.copy_local_to_staging("large.bin", "task-1"),
        Err(AppError::ModelTooLarge)
    ));
}

#[test]
fn symlinked_directories_are_rejected() {
    let root = tempdir();
    let store = AssetStore::new(&root, 1_024).expect("store");
    std::fs::create_dir_all(root.join("target")).expect("target");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(root.join("target"), root.join("link")).expect("symlink");
        assert!(matches!(
            store.model_dir("link"),
            Err(AppError::PathOutsideRoot)
        ));
        assert!(matches!(
            store.copy_local_to_staging("link/asset.bin", "task-1"),
            Err(AppError::PathOutsideRoot)
        ));
    }
}

#[test]
fn manifests_are_validated_and_exposed() {
    let root = tempdir();
    let store = AssetStore::new(&root, 1_024).expect("store");
    std::fs::write(root.join("source.bin"), b"asset").expect("write");
    let digest = digest_file(&root.join("source.bin")).expect("digest").0;
    let staging = store
        .copy_local_to_staging("source.bin", "task-1")
        .expect("staging");
    let manifest = store.commit(&staging, "demo", &digest).expect("commit");
    assert_eq!(manifest.size_bytes, 5);
    assert!(store.is_ready("demo"));
    assert_eq!(store.size_bytes("demo"), 5);
    let (asset, loaded) = store.ready_asset("demo").expect("ready");
    assert_eq!(std::fs::read(asset).expect("asset"), b"asset");
    assert_eq!(loaded.digest, digest);
    assert!(matches!(
        store.ready_asset("missing"),
        Err(AppError::ModelNotReady)
    ));

    let dir = store.model_dir("demo").expect("dir");
    std::fs::write(
        dir.join(MANIFEST_FILE),
        r#"{"model_id":"other","digest":"sha256:bad","size_bytes":5,"activated_at":0}"#,
    )
    .expect("manifest");
    assert!(!store.is_ready("demo"));
}

#[test]
fn commits_reject_outside_digest_and_size_mismatches() {
    let root = tempdir();
    let store = AssetStore::new(&root, 5).expect("store");
    std::fs::write(root.join("source.bin"), b"asset").expect("write");
    let staging = store
        .copy_local_to_staging("source.bin", "task-1")
        .expect("staging");

    assert!(matches!(
        store.commit(&staging, "demo", "sha256:wrong"),
        Err(AppError::DigestMismatch)
    ));
    assert!(!staging.exists());

    let staging = store.staging_path("task-2").expect("staging");
    std::fs::write(&staging, b"too large").expect("write");
    assert!(matches!(
        store.commit(&staging, "demo", &digest_file(&staging).expect("digest").0),
        Err(AppError::ModelTooLarge)
    ));

    let outside = tempdir().join("outside.bin");
    std::fs::write(&outside, b"asset").expect("write");
    assert!(matches!(
        store.commit(&outside, "demo", "sha256:anything"),
        Err(AppError::PathOutsideRoot)
    ));
}

#[test]
fn staging_names_are_confined() {
    let root = tempdir();
    let store = AssetStore::new(&root, 1_024).expect("store");
    assert!(store.staging_path("valid-task").is_ok());
    for invalid in ["", "../escape", "with/slash", &"a".repeat(65)] {
        assert!(matches!(
            store.staging_path(invalid),
            Err(AppError::Internal)
        ));
    }
}

#[test]
fn committed_assets_cannot_be_replaced_by_symlinks() {
    let root = tempdir();
    let store = AssetStore::new(&root, 1_024).expect("store");
    std::fs::write(root.join("source.bin"), b"asset").expect("write");
    let digest = digest_file(&root.join("source.bin")).expect("digest").0;
    let directory = store.model_dir("demo").expect("dir");
    std::fs::create_dir_all(&directory).expect("dir");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(root.join("source.bin"), directory.join(ASSET_FILE))
            .expect("symlink");
        let staging = store
            .copy_local_to_staging("source.bin", "task-1")
            .expect("staging");
        assert!(matches!(
            store.commit(&staging, "demo", &digest),
            Err(AppError::PathOutsideRoot)
        ));
    }
}

#[test]
fn missing_files_and_directories_fail_closed() {
    let root = tempdir();
    let _store = AssetStore::new(&root, 1_024).expect("store");
    assert!(digest_file(&root.join("missing")).is_err());
    let file_root = root.join("file-root");
    std::fs::write(&file_root, b"file").expect("write");
    assert!(matches!(
        AssetStore::new(&file_root, 1),
        Err(AppError::Unavailable)
    ));
}

fn tempdir() -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("torviello-asset-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&path).expect("tempdir");
    path
}

fn root() -> PathBuf {
    let root = std::env::temp_dir().join(format!("torviello-asset-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("temp");
    root
}

fn code<T>(result: Result<T, AppError>) -> &'static str {
    result.err().expect("an error").code()
}

#[cfg(unix)]
#[test]
fn a_staging_directory_that_is_a_symlink_stops_the_store_from_opening() {
    let base = root();
    let elsewhere = base.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).expect("target");
    let store_root = base.join("store");
    std::fs::create_dir_all(&store_root).expect("store");
    std::os::unix::fs::symlink(&elsewhere, store_root.join(STAGING_DIR)).expect("symlink");
    assert_eq!(
        code(AssetStore::new(&store_root, 64)),
        AppError::PathOutsideRoot.code()
    );
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn the_store_reports_its_canonical_root_and_size_cap() {
    let base = root();
    let store = AssetStore::new(&base, 64).expect("store");
    assert_eq!(store.root(), std::fs::canonicalize(&base).expect("canon"));
    assert_eq!(store.max_bytes(), 64);
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn an_asset_whose_size_no_longer_matches_its_manifest_is_not_ready() {
    let base = root();
    let store = AssetStore::new(&base, 1024).expect("store");
    std::fs::write(store.root().join("model.bin"), b"twelve bytes").expect("source");
    let staged = store
        .copy_local_to_staging("model.bin", "task-1")
        .expect("stage");
    let (digest, _) = digest_file(&staged).expect("digest");
    store.commit(&staged, "demo", &digest).expect("commit");
    assert!(store.is_ready("demo"));
    std::fs::write(store.root().join("demo").join(ASSET_FILE), b"short").expect("tamper");
    assert!(
        !store.is_ready("demo"),
        "a size mismatch must disable the model"
    );
    assert_eq!(
        code(store.ready_asset("demo")),
        AppError::ModelNotReady.code()
    );
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn a_directory_or_a_path_through_a_file_is_not_a_local_source() {
    let base = root();
    let store = AssetStore::new(&base, 1024).expect("store");
    std::fs::create_dir_all(store.root().join("folder")).expect("folder");
    std::fs::write(store.root().join("model.bin"), b"bytes").expect("file");
    assert_eq!(
        code(store.copy_local_to_staging("folder", "task-2")),
        AppError::InvalidSource.code()
    );
    for relative in ["model.bin/child", "model.bin/../model.bin"] {
        assert_eq!(
            code(store.validate_local_source(relative)),
            AppError::PathOutsideRoot.code(),
            "{relative}"
        );
    }
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn symlink_screening_refuses_any_non_normal_component() {
    let base = root();
    assert_eq!(
        code(reject_symlink_components(&base, Path::new("../escape"))),
        AppError::PathOutsideRoot.code()
    );
    assert!(reject_symlink_components(&base, Path::new("a/b")).is_ok());
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn a_copy_that_outgrows_the_cap_is_removed_and_refused() {
    let base = root();
    let source = base.join("big.bin");
    std::fs::write(&source, vec![7_u8; 100]).expect("source");
    let destination = base.join("out.part");
    let mut reader = std::fs::File::open(&source).expect("open");
    assert_eq!(
        code(write_bounded(&mut reader, &destination, 10)),
        AppError::ModelTooLarge.code()
    );
    assert!(!destination.exists(), "the partial copy must be deleted");
    let _ = std::fs::remove_dir_all(base);
}

/// The containment guards refuse what a weakened validation would let through:
/// a directory that is not a direct child of the root, a symlinked child, a
/// resolved asset outside the root, and a symlinked asset path.
#[test]
fn containment_guards_refuse_escapes_and_symlinks() {
    let root = tempdir();
    let child = root.join("model");
    std::fs::create_dir_all(&child).expect("child");
    assert!(ensure_child(&root, &child).is_ok());
    assert!(matches!(
        ensure_child(&root, &root.join("a").join("b")),
        Err(AppError::PathOutsideRoot)
    ));
    let outside = tempdir();
    let linked = root.join("linked");
    std::os::unix::fs::symlink(&outside, &linked).expect("symlink");
    assert!(matches!(
        ensure_child(&root, &linked),
        Err(AppError::PathOutsideRoot)
    ));

    let asset = child.join(ASSET_FILE);
    std::fs::write(&asset, b"x").expect("asset");
    assert!(ensure_contained(&root, &asset, &asset).is_ok());
    assert!(matches!(
        ensure_contained(&root, &outside.join(ASSET_FILE), &asset),
        Err(AppError::PathOutsideRoot)
    ));
    let linked_asset = child.join("linked-asset");
    std::os::unix::fs::symlink(&asset, &linked_asset).expect("symlink");
    assert!(matches!(
        ensure_contained(&root, &asset, &linked_asset),
        Err(AppError::PathOutsideRoot)
    ));
}

/// Commit `bytes` as `model_id` through the real staging path.
fn commit_bytes(store: &AssetStore, root: &Path, model_id: &str, bytes: &[u8]) -> super::Manifest {
    let source = root.join(format!("{model_id}-source.bin"));
    std::fs::write(&source, bytes).expect("write");
    let digest = digest_file(&source).expect("digest").0;
    let staging = store
        .copy_local_to_staging(
            source
                .file_name()
                .and_then(|name| name.to_str())
                .expect("name"),
            &format!("task-{model_id}"),
        )
        .expect("staging");
    store.commit(&staging, model_id, &digest).expect("commit")
}

/// Set a file's mtime `seconds` into the past (the cache skips young manifests).
fn backdate(path: &Path, seconds: u64) -> std::time::SystemTime {
    let when = std::time::SystemTime::now() - std::time::Duration::from_secs(seconds);
    std::fs::File::options()
        .write(true)
        .open(path)
        .expect("open")
        .set_modified(when)
        .expect("set mtime");
    when
}

fn reads(store: &AssetStore) -> usize {
    store.reads.load(std::sync::atomic::Ordering::SeqCst)
}

#[test]
fn a_settled_manifest_is_read_once_and_then_served_from_the_cache() {
    // T-CACHE-01: with the window at zero, steady-state lookups cost two stat
    // calls and no read.
    let root = tempdir();
    let store = AssetStore::new(&root, 1_024)
        .expect("store")
        .with_revalidation(std::time::Duration::ZERO);
    let committed = commit_bytes(&store, &root, "demo", b"asset");
    backdate(
        &store.model_dir("demo").expect("dir").join(MANIFEST_FILE),
        60,
    );
    let before = reads(&store);
    for _ in 0..5 {
        assert_eq!(store.manifest("demo").as_ref(), Some(&committed));
    }
    assert!(store.is_ready("demo"));
    assert_eq!(store.size_bytes("demo"), 5);
    assert_eq!(reads(&store) - before, 1);
    // Clones share one cache (AppState holds the store behind an Arc, but be safe).
    assert_eq!(store.clone().manifest("demo").as_ref(), Some(&committed));
    assert_eq!(reads(&store) - before, 1);
}

#[test]
fn a_manifest_younger_than_two_seconds_is_never_cached() {
    // T-CACHE-02: a same-length rewrite inside the timestamp granularity cannot hide.
    let root = tempdir();
    let store = AssetStore::new(&root, 1_024).expect("store");
    commit_bytes(&store, &root, "demo", b"asset");
    let before = reads(&store);
    assert!(store.manifest("demo").is_some());
    assert!(store.manifest("demo").is_some());
    assert_eq!(reads(&store) - before, 2);
}

#[test]
fn an_out_of_band_rewrite_with_the_same_length_and_mtime_is_seen() {
    // T-CACHE-03 (F4): only the inode change time differs; the next lookup must
    // read the new manifest, whose size no longer matches the asset.
    let root = tempdir();
    let store = AssetStore::new(&root, 1_024)
        .expect("store")
        .with_revalidation(std::time::Duration::ZERO);
    let committed = commit_bytes(&store, &root, "demo", b"asset");
    let manifest_path = store.model_dir("demo").expect("dir").join(MANIFEST_FILE);
    let settled = backdate(&manifest_path, 60);
    assert_eq!(store.manifest("demo").as_ref(), Some(&committed));
    let text = std::fs::read_to_string(&manifest_path).expect("read");
    let rewritten = text.replace("\"size_bytes\":5", "\"size_bytes\":6");
    assert_ne!(text, rewritten);
    assert_eq!(text.len(), rewritten.len());
    // Let the ctime clock move on before the in-place rewrite.
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&manifest_path, rewritten).expect("rewrite in place");
    std::fs::File::options()
        .write(true)
        .open(&manifest_path)
        .expect("open")
        .set_modified(settled)
        .expect("restore mtime");
    assert_eq!(store.manifest("demo"), None);
    assert!(!store.is_ready("demo"));
}

#[test]
fn an_asset_that_changes_length_or_disappears_is_not_ready() {
    // T-CACHE-03 (asset side): the asset length is part of the stamp.
    let root = tempdir();
    let store = AssetStore::new(&root, 1_024)
        .expect("store")
        .with_revalidation(std::time::Duration::ZERO);
    commit_bytes(&store, &root, "demo", b"asset");
    let dir = store.model_dir("demo").expect("dir");
    backdate(&dir.join(MANIFEST_FILE), 60);
    assert!(store.is_ready("demo"));
    std::fs::write(dir.join(ASSET_FILE), b"assets").expect("grow");
    assert!(!store.is_ready("demo"));
    std::fs::remove_file(dir.join(ASSET_FILE)).expect("remove");
    assert!(!store.is_ready("demo"));
}

#[test]
fn a_commit_replaces_the_cached_manifest() {
    // T-CACHE-04: commit renames a new manifest into place and drops the entry.
    let root = tempdir();
    let store = AssetStore::new(&root, 1_024).expect("store");
    commit_bytes(&store, &root, "demo", b"asset");
    backdate(
        &store.model_dir("demo").expect("dir").join(MANIFEST_FILE),
        60,
    );
    assert!(store.manifest("demo").is_some());
    let second = commit_bytes(&store, &root, "demo", b"other");
    assert_eq!(
        store.manifest("demo").map(|m| m.digest),
        Some(second.digest)
    );
}

#[test]
fn digests_match_known_vectors_and_an_independent_tool() {
    // T-HASH-02: the exact digest string is pinned. Characterization on sha2 0.10;
    // it must hold unchanged after any change of hashing backend.
    let root = tempdir();
    let cases: [(&[u8], &str); 2] = [
        (
            b"abc",
            "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        ),
        (
            b"",
            "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        ),
    ];
    for (index, (bytes, expected)) in cases.iter().enumerate() {
        let path = root.join(format!("vector-{index}.bin"));
        std::fs::write(&path, bytes).expect("write");
        assert_eq!(
            digest_file(&path).expect("digest"),
            ((*expected).to_owned(), bytes.len() as u64)
        );
    }
    // 44.6 MB (the ResNet-18 asset size) of deterministic bytes, an odd length
    // so the last read is partial; compared with `shasum -a 256`, which shares no code.
    let size = 44_600_013_usize;
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let bytes: Vec<u8> = (0..size)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state.to_le_bytes()[0]
        })
        .collect();
    let path = root.join("large.bin");
    std::fs::write(&path, &bytes).expect("write");
    let output = std::process::Command::new("shasum")
        .args(["-a", "256"])
        .arg(&path)
        .output()
        .expect("shasum");
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).expect("utf8");
    let independent = text.split_whitespace().next().expect("hex");
    assert_eq!(
        digest_file(&path).expect("digest"),
        (format!("sha256:{independent}"), size as u64)
    );
}

fn hashes(store: &AssetStore) -> usize {
    store.hashes.load(std::sync::atomic::Ordering::SeqCst)
}

/// A committed, settled asset: its path and its committed digest.
fn settled_asset(store: &AssetStore, root: &Path) -> (PathBuf, String) {
    let committed = commit_bytes(store, root, "demo", b"asset bytes");
    let (path, _) = store.ready_asset("demo").expect("ready");
    backdate(&path, 60);
    (path, committed.digest)
}

/// Overwrite the first byte in place: same length, new mtime and ctime.
fn flip_first_byte(path: &Path) {
    use std::io::{Seek, SeekFrom, Write};
    // Let the ctime clock move on before the in-place write.
    std::thread::sleep(std::time::Duration::from_millis(20));
    let mut file = std::fs::File::options()
        .write(true)
        .open(path)
        .expect("open");
    file.seek(SeekFrom::Start(0)).expect("seek");
    file.write_all(b"X").expect("write");
}

#[test]
fn an_unchanged_asset_reuses_its_digest_at_load() {
    // T-DCACHE-01 (FR-3): the second load of an unchanged, settled asset does not hash.
    let root = tempdir();
    let store = AssetStore::new(&root, 1_024).expect("store");
    let (path, committed) = settled_asset(&store, &root);
    let before = hashes(&store);
    for _ in 0..3 {
        assert_eq!(
            store
                .digest_for_load(&path, "demo", true)
                .expect("digest")
                .0,
            committed
        );
    }
    assert_eq!(hashes(&store) - before, 1);
}

#[test]
fn a_byte_flip_with_the_same_length_forces_a_rehash() {
    // T-DCACHE-02 (FR-3, F3): length kept, mtime and ctime move: hash again.
    let root = tempdir();
    let store = AssetStore::new(&root, 1_024).expect("store");
    let (path, committed) = settled_asset(&store, &root);
    store.digest_for_load(&path, "demo", true).expect("digest");
    flip_first_byte(&path);
    backdate(&path, 60);
    let before = hashes(&store);
    let (digest, bytes) = store.digest_for_load(&path, "demo", true).expect("digest");
    assert_eq!(hashes(&store) - before, 1);
    assert_ne!(digest, committed);
    assert_eq!((digest, bytes), digest_file(&path).expect("digest"));
}

#[test]
fn restoring_the_mtime_after_a_write_still_forces_a_rehash() {
    // T-DCACHE-03 (FR-3, F4): only the inode change time differs, and a process
    // without root cannot set it back.
    let root = tempdir();
    let store = AssetStore::new(&root, 1_024).expect("store");
    let committed = commit_bytes(&store, &root, "demo", b"asset bytes");
    let (path, _) = store.ready_asset("demo").expect("ready");
    let settled = backdate(&path, 60);
    store.digest_for_load(&path, "demo", true).expect("digest");
    flip_first_byte(&path);
    std::fs::File::options()
        .write(true)
        .open(&path)
        .expect("open")
        .set_modified(settled)
        .expect("restore mtime");
    let before = hashes(&store);
    let digest = store
        .digest_for_load(&path, "demo", true)
        .expect("digest")
        .0;
    assert_eq!(hashes(&store) - before, 1);
    assert_ne!(digest, committed.digest);
}

#[test]
fn the_digest_cache_flag_off_hashes_every_load() {
    // T-DCACHE-05 (FR-4): TORCH_DIGEST_CACHE=0 reaches here as reuse = false.
    let root = tempdir();
    let store = AssetStore::new(&root, 1_024).expect("store");
    let (path, committed) = settled_asset(&store, &root);
    let before = hashes(&store);
    for _ in 0..3 {
        assert_eq!(
            store
                .digest_for_load(&path, "demo", false)
                .expect("digest")
                .0,
            committed
        );
    }
    assert_eq!(hashes(&store) - before, 3);
}

#[test]
fn an_asset_younger_than_two_seconds_is_hashed_every_load() {
    // T-DCACHE-06: a same-length rewrite inside the timestamp granularity cannot hide.
    let root = tempdir();
    let store = AssetStore::new(&root, 1_024).expect("store");
    commit_bytes(&store, &root, "demo", b"asset bytes");
    let (path, _) = store.ready_asset("demo").expect("ready");
    let before = hashes(&store);
    store.digest_for_load(&path, "demo", true).expect("digest");
    store.digest_for_load(&path, "demo", true).expect("digest");
    assert_eq!(hashes(&store) - before, 2);
}

fn stats(store: &AssetStore) -> usize {
    store.stats.load(std::sync::atomic::Ordering::SeqCst)
}

#[test]
fn the_catalog_revalidates_at_most_every_250_ms_by_default() {
    // T-CACHE-05 (D3 b, FR-5): the owner-chosen window is the default.
    let root = tempdir();
    let store = AssetStore::new(&root, 1_024).expect("store");
    assert_eq!(store.revalidate, std::time::Duration::from_millis(250));
}

#[test]
fn lookups_inside_the_window_make_no_stat_call() {
    // T-CACHE-05: a cached entry checked less than one window ago is served as is.
    let root = tempdir();
    let store = AssetStore::new(&root, 1_024)
        .expect("store")
        .with_revalidation(std::time::Duration::from_hours(1));
    let committed = commit_bytes(&store, &root, "demo", b"asset");
    backdate(
        &store.model_dir("demo").expect("dir").join(MANIFEST_FILE),
        60,
    );
    assert_eq!(store.manifest("demo").as_ref(), Some(&committed));
    let (before_stats, before_reads) = (stats(&store), reads(&store));
    for _ in 0..5 {
        assert_eq!(store.manifest("demo").as_ref(), Some(&committed));
    }
    assert_eq!(
        (stats(&store) - before_stats, reads(&store) - before_reads),
        (0, 0)
    );
}

#[test]
fn a_change_is_served_stale_inside_the_window_and_seen_after_it() {
    // T-CACHE-05 (F6): the asset disappears; inside the window the cached entry is
    // served, and the first lookup after the window sees the change.
    let root = tempdir();
    let window = std::time::Duration::from_millis(200);
    let store = AssetStore::new(&root, 1_024)
        .expect("store")
        .with_revalidation(window);
    commit_bytes(&store, &root, "demo", b"asset");
    let dir = store.model_dir("demo").expect("dir");
    backdate(&dir.join(MANIFEST_FILE), 60);
    let checked = std::time::Instant::now();
    assert!(store.is_ready("demo"));
    std::fs::remove_file(dir.join(ASSET_FILE)).expect("remove");
    let stale = store.is_ready("demo");
    if checked.elapsed() < window {
        assert!(stale, "served from the cache inside the window");
    }
    std::thread::sleep(window);
    assert!(!store.is_ready("demo"));
}
