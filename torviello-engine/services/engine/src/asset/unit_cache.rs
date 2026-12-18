// Copyright (c) 2026 Torviello.
//! Unit tests for the asset store's manifest cache, digest cache and catalog revalidation window.

use std::path::{Path, PathBuf};

use super::tests::tempdir;
use super::{ASSET_FILE, AssetStore, MANIFEST_FILE, digest_file};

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
