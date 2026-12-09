// Copyright (c) 2026 Torviello.
use proptest::prelude::*;
use std::path::Path;

use torviello_engine::error::AppError;
use torviello_engine::security::{MAX_BODY_BYTES, confine_path, sanitize_input};

#[test]
fn payload_limit_is_bounded() {
    let oversized = "a".repeat(MAX_BODY_BYTES + 1);
    assert!(sanitize_input(&oversized).is_err());
}

#[test]
fn nul_byte_is_rejected() {
    assert!(sanitize_input("a\0b").is_err());
}

#[test]
fn confined_paths_stay_under_the_root() {
    let root = Path::new("/srv/models");
    assert_eq!(
        confine_path(root, Path::new("seed/a.bin")).expect("relative path"),
        Path::new("/srv/models/seed/a.bin")
    );
    // `..` is refused outright, and an absolute path would replace the root
    // when joined, so it is refused too.
    for escape in [
        "../etc/passwd",
        "seed/../../x",
        "/etc/passwd",
        "/srv/other/a.bin",
    ] {
        assert!(
            matches!(
                confine_path(root, Path::new(escape)),
                Err(AppError::Forbidden)
            ),
            "{escape}"
        );
    }
    // An absolute path that already lies under the root is the same file.
    assert_eq!(
        confine_path(root, Path::new("/srv/models/a.bin")).expect("under the root"),
        Path::new("/srv/models/a.bin")
    );
}

proptest! {
    #[test]
    fn sanitizer_never_returns_nul(value in ".{0,128}") {
        if let Ok(clean) = sanitize_input(&value) {
            prop_assert!(!clean.contains('\0'));
        }
    }
}
