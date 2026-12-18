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

pub(super) fn tempdir() -> std::path::PathBuf {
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
