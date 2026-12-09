// Copyright (c) 2026 Torviello.
//! The freeze cache's trust checks against real files in a scratch directory.
use std::fs;

use super::{cached_ok, sidecar, write_copy};
use crate::runtime::test_support::scratch;

#[test]
fn a_sidecar_that_cannot_be_read_as_text_makes_the_cache_untrusted() {
    let dir = scratch("freeze-sidecar");
    let (source, target) = (dir.join("asset.bin"), dir.join("copy.pt"));
    fs::write(&source, b"source").expect("source");
    fs::write(&target, b"frozen").expect("target");
    let (digest, _) = crate::asset::digest_file(&target).expect("digest");
    fs::write(sidecar(&target), digest.as_bytes()).expect("sidecar");
    assert!(cached_ok(&source, &target), "a matching sidecar is trusted");
    fs::write(sidecar(&target), [0xff, 0xfe, 0xfd]).expect("garbled sidecar");
    assert!(!cached_ok(&source, &target), "non-UTF-8 sidecar is refused");
    fs::write(sidecar(&target), "sha256:not-the-digest").expect("wrong sidecar");
    assert!(!cached_ok(&source, &target), "wrong digest is refused");
}

#[test]
fn a_sidecar_name_too_long_for_the_filesystem_fails_the_copy_and_leaves_no_partial() {
    let dir = scratch("freeze-long");
    let source = dir.join("asset.bin");
    fs::write(&source, b"source").expect("source");
    // The target's partial name fits the 255-byte limit, the sidecar's does not.
    let target = dir.join("t".repeat(210));
    assert!(!write_copy(&source, &target));
    let leftovers: Vec<_> = fs::read_dir(&dir)
        .expect("dir")
        .map(|entry| entry.expect("entry").file_name())
        .collect();
    assert_eq!(leftovers, vec![std::ffi::OsString::from("asset.bin")]);
}
