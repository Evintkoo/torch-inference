// Copyright (c) 2026 Torviello.
//! T-CUST-5 (FR-C4): the keyword exists in exactly one file of the workspace,
//! `crates/freeze-shim/src/lib.rs`; the shim crate is the only one that allows
//! it (`unsafe_code` allow), and its clippy table equals the workspace's.
use std::fs;
use std::path::{Path, PathBuf};

/// Spelled in pieces so this file does not trip its own scan.
const KEYWORD: &str = concat!("uns", "afe");

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n == "target") {
                continue;
            }
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Lines of code that carry the keyword (comments are not code).
fn unsafe_lines(file: &Path) -> Vec<String> {
    fs::read_to_string(file)
        .expect("read")
        .lines()
        .map(|line| line.split("//").next().unwrap_or("").to_owned())
        .filter(|code| {
            code.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .any(|word| word == KEYWORD)
        })
        .collect()
}

#[test]
fn only_the_shim_lib_rs_contains_unsafe() {
    let mut files = Vec::new();
    for dir in ["services", "crates", "src", "tests"] {
        rust_files(&root().join(dir), &mut files);
    }
    assert!(files.len() > 50, "walked too little: {}", files.len());
    let allowed = root().join("crates/freeze-shim/src/lib.rs");
    let offenders: Vec<_> = files
        .iter()
        .filter(|f| **f != allowed && !unsafe_lines(f).is_empty())
        .collect();
    assert!(
        offenders.is_empty(),
        "keyword outside the shim: {offenders:?}"
    );
    assert!(
        !unsafe_lines(&allowed).is_empty(),
        "the exception file lost its keyword"
    );
}

#[test]
fn every_unsafe_block_has_a_safety_comment() {
    let text = fs::read_to_string(root().join("crates/freeze-shim/src/lib.rs")).expect("lib.rs");
    let lines: Vec<_> = text.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        if line.contains(&format!("{KEYWORD} {{")) || line.contains(&format!("{KEYWORD} extern")) {
            assert!(
                lines[..i]
                    .iter()
                    .rev()
                    .take(4)
                    .any(|l| l.contains("SAFETY")),
                "line {} has no SAFETY comment",
                i + 1
            );
        }
    }
}

#[test]
fn only_the_shim_crate_allows_unsafe_and_other_manifests_forbid_it() {
    let workspace = fs::read_to_string(root().join("Cargo.toml")).expect("workspace");
    assert!(workspace.contains("unsafe_code = \"forbid\""));
    let shim = fs::read_to_string(root().join("crates/freeze-shim/Cargo.toml")).expect("shim");
    assert!(shim.contains("unsafe_code = \"allow\""));
    let engine = fs::read_to_string(root().join("services/engine/Cargo.toml")).expect("engine");
    assert!(
        engine.contains("[lints]\nworkspace = true"),
        "engine must inherit forbid"
    );
    assert!(!engine.contains("unsafe_code"));
}

#[test]
fn the_shim_clippy_table_equals_the_workspace_table() {
    let table = |path: &str, header: &str| -> Vec<String> {
        fs::read_to_string(root().join(path))
            .expect("manifest")
            .split(header)
            .nth(1)
            .expect("table")
            .lines()
            .skip(1)
            .take_while(|l| !l.trim().is_empty() && !l.starts_with('['))
            .map(str::to_owned)
            .collect()
    };
    let workspace = table("Cargo.toml", "[workspace.lints.clippy]");
    let shim = table("crates/freeze-shim/Cargo.toml", "[lints.clippy]");
    assert!(workspace.len() >= 5);
    assert_eq!(workspace, shim);
}
