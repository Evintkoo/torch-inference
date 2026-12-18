// Copyright (c) 2026 Torviello.
//! T-CUST-5 (safe wrapper), F3: `freeze_to` turns a real `TorchScript` file into a
//! new frozen one, and every bad input is an error, not a crash.
use std::path::{Path, PathBuf};

use torviello_freeze_shim::{ShimError, freeze_to};

/// The real bench ResNet-18 asset the engine serves.
fn resnet() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../torviello-bench/benchmarks/fixtures/models/resnet18/resnet18.pt")
}

#[cfg(shim_native)]
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("freeze-shim-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

#[cfg(shim_native)]
#[test]
fn freezes_a_real_torchscript_file() {
    let dir = scratch("ok");
    for (optimize, name) in [(false, "frozen.pt"), (true, "optimized.pt")] {
        let dst = dir.join(name);
        freeze_to(&resnet(), &dst, optimize).expect("freeze");
        assert!(std::fs::metadata(&dst).expect("written").len() > 1_000_000);
    }
}

#[cfg(shim_native)]
#[test]
fn a_missing_source_is_a_load_error_and_writes_nothing() {
    let dir = scratch("missing");
    let dst = dir.join("out.pt");
    assert_eq!(
        freeze_to(&dir.join("nope.pt"), &dst, false),
        Err(ShimError::Load)
    );
    assert!(!dst.exists());
}

#[cfg(shim_native)]
#[test]
fn a_file_that_is_not_torchscript_is_a_load_error() {
    let dir = scratch("garbage");
    let src = dir.join("garbage.pt");
    std::fs::write(&src, b"not a torchscript archive").expect("write");
    assert_eq!(
        freeze_to(&src, &dir.join("o.pt"), true),
        Err(ShimError::Load)
    );
}

#[cfg(shim_native)]
#[test]
fn an_unwritable_destination_is_a_save_error() {
    let dir = scratch("save");
    let dst = dir.join("no-such-dir").join("out.pt");
    assert_eq!(freeze_to(&resnet(), &dst, false), Err(ShimError::Save));
}

#[test]
fn a_path_with_a_nul_byte_is_refused_before_the_native_call() {
    let bad = Path::new("a\0b.pt");
    assert_eq!(
        freeze_to(bad, Path::new("out.pt"), false),
        Err(ShimError::InvalidPath)
    );
}

/// F3: with no libtorch at build time the library is absent and says so.
#[cfg(not(shim_native))]
#[test]
fn without_the_native_library_every_call_is_unavailable() {
    assert_eq!(
        freeze_to(&resnet(), Path::new("out.pt"), false),
        Err(ShimError::Unavailable)
    );
}

/// Every refusal has its own words, and none carries libtorch text or a path.
#[test]
fn every_error_says_what_failed_in_its_own_words() {
    let all = [
        (ShimError::Unavailable, "freeze shim not built"),
        (ShimError::InvalidPath, "path not usable"),
        (ShimError::Load, "source did not load"),
        (ShimError::Freeze, "freeze failed"),
        (ShimError::Save, "destination not written"),
    ];
    for (error, words) in all {
        assert_eq!(error.to_string(), words);
        let as_error: &dyn std::error::Error = &error;
        assert!(as_error.source().is_none());
    }
}

/// A module that loads but cannot be frozen (its forward returns itself,
/// see `fixtures/make_returns_self.py`) is a freeze error and writes nothing.
#[cfg(shim_native)]
#[test]
fn a_module_that_cannot_be_frozen_is_a_freeze_error_and_writes_nothing() {
    let dir = scratch("unfreezable");
    let dst = dir.join("out.pt");
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/returns_self.pt");
    assert_eq!(freeze_to(&src, &dst, false), Err(ShimError::Freeze));
    assert!(!dst.exists());
}
