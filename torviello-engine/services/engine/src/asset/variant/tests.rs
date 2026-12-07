// Copyright (c) 2026 Torviello.
use std::collections::BTreeMap;

use super::*;
use crate::asset::{ASSET_FILE, MANIFEST_FILE, digest_file};

fn store_with(variants: &[(&str, &str, &[u8])]) -> (AssetStore, PathBuf) {
    let root = std::env::temp_dir().join(format!("torviello-variant-{}", uuid::Uuid::new_v4()));
    let directory = root.join("demo");
    fs::create_dir_all(&directory).expect("dir");
    fs::write(directory.join(ASSET_FILE), b"plain").expect("plain");
    let mut entries = BTreeMap::new();
    for (name, file, bytes) in variants {
        fs::write(directory.join(file), bytes).expect("variant");
        let (digest, size_bytes) = digest_file(&directory.join(file)).expect("digest");
        entries.insert(
            (*name).to_owned(),
            VariantAsset {
                file: (*file).to_owned(),
                digest,
                size_bytes,
            },
        );
    }
    let (digest, size_bytes) = digest_file(&directory.join(ASSET_FILE)).expect("digest");
    let manifest = Manifest {
        model_id: "demo".to_owned(),
        digest,
        size_bytes,
        activated_at: 1,
        variants: entries,
    };
    fs::write(
        directory.join(MANIFEST_FILE),
        serde_json::to_vec(&manifest).expect("json"),
    )
    .expect("manifest");
    (AssetStore::new(&root, 1_024).expect("store"), directory)
}

#[test]
fn plain_and_unregistered_variants_serve_the_asset_itself() {
    let (store, _) = store_with(&[("frozen", "asset.frozen.bin", b"frozen")]);
    for requested in ["plain", "fused", "channels_last"] {
        let (path, manifest, served) = store.ready_variant("demo", requested).expect(requested);
        assert!(path.ends_with(ASSET_FILE), "{requested}");
        assert_eq!((served.as_str(), manifest.size_bytes), ("plain", 5));
    }
}

#[test]
fn a_registered_variant_serves_its_file_with_its_own_digest() {
    let (store, _) = store_with(&[("frozen", "asset.frozen.bin", b"frozen")]);
    let (path, manifest, served) = store.ready_variant("demo", "frozen").expect("frozen");
    assert!(path.ends_with("asset.frozen.bin"));
    assert_eq!(served, "frozen");
    assert_eq!(manifest.size_bytes, 6);
    assert_eq!(manifest.digest, digest_file(&path).expect("digest").0);
}

#[test]
fn a_file_name_that_is_not_a_plain_name_is_refused() {
    for file in ["../asset.bin", "sub/asset.frozen.bin", "/etc/passwd", ".."] {
        let (store, directory) = store_with(&[("frozen", "asset.frozen.bin", b"frozen")]);
        let text = fs::read_to_string(directory.join(MANIFEST_FILE)).expect("manifest");
        fs::write(
            directory.join(MANIFEST_FILE),
            text.replace("asset.frozen.bin", file),
        )
        .expect("rewrite");
        assert!(
            matches!(
                store.ready_variant("demo", "frozen"),
                Err(AppError::PathOutsideRoot)
            ),
            "{file}"
        );
    }
}

#[test]
fn a_missing_or_resized_variant_file_is_not_ready() {
    let (store, directory) = store_with(&[("frozen", "asset.frozen.bin", b"frozen")]);
    fs::write(directory.join("asset.frozen.bin"), b"frozen but longer").expect("resize");
    assert!(matches!(
        store.ready_variant("demo", "frozen"),
        Err(AppError::ModelNotReady)
    ));
    fs::remove_file(directory.join("asset.frozen.bin")).expect("remove");
    assert!(matches!(
        store.ready_variant("demo", "frozen"),
        Err(AppError::ModelNotReady)
    ));
}

#[cfg(unix)]
#[test]
fn a_symlinked_variant_file_is_refused() {
    let (store, directory) = store_with(&[("frozen", "asset.frozen.bin", b"frozen")]);
    fs::remove_file(directory.join("asset.frozen.bin")).expect("remove");
    std::os::unix::fs::symlink(
        directory.join(ASSET_FILE),
        directory.join("asset.frozen.bin"),
    )
    .expect("link");
    assert!(matches!(
        store.ready_variant("demo", "frozen"),
        Err(AppError::PathOutsideRoot)
    ));
}
