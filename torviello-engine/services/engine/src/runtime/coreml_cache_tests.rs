// Copyright (c) 2026 Torviello.
//! A verdict holds for the graph it was reached on and no other: what it
//! records, and what makes the engine compare again.
use std::path::Path;

use super::Request;
use super::tests::on_a_mac::fields;
use super::tests::{Dir, fixture, load, load_with, spec};
use crate::config::OnnxSessions;
use crate::runtime::onnx::load_on;
use crate::runtime::test_support::capture;

/// The events of a load that has to run on `CoreML`.
fn events(path: &Path) -> Vec<serde_json::Value> {
    capture(|| load(path, "sha256:open", true).expect("coreml")).1
}

fn load_once(path: &Path) {
    let request = Request::new(path, "sha256:open", true);
    let sessions = OnnxSessions { cpu: 1, coreml: 1 };
    load_on(&spec(), path, 1 << 20, (1, sessions), Some(&request)).expect("coreml");
}

fn compared(path: &Path) -> usize {
    fields(&events(path), "coreml_answers_checked").len()
}

/// `text` with the line that starts with `name` saying something else.
fn changed(text: &str, name: &str) -> String {
    let start = format!("{name} ");
    assert!(text.lines().any(|line| line.starts_with(&start)), "{text}");
    text.lines()
        .map(|line| {
            if line.starts_with(&start) {
                format!("{start}other\n")
            } else {
                format!("{line}\n")
            }
        })
        .collect()
}

fn marker(dir: &Path) -> std::path::PathBuf {
    dir.join(".coreml-open/static-3x16x16/answers")
}

/// ONNX Runtime names what it compiled after the model's path, so a folder that
/// moved gets a second graph, and that one has not been compared.
#[test]
fn a_graph_compiled_for_another_path_is_compared_too() {
    let (first, second) = (Dir::new(), Dir::new());
    let path = first.model("tiny-conv-open");
    assert_eq!(compared(&path), 1);
    let moved = second.0.join("moved");
    std::fs::rename(&first.0, &moved).expect("move");
    let path = moved.join("model.onnx");
    // One session: a second one would find the entry there and compare anyway.
    let loaded = capture(|| load_once(&path)).1;
    assert_eq!(
        fields(&loaded, "coreml_session_ready")[0]["cache_hit"],
        false
    );
    assert_eq!(
        fields(&loaded, "coreml_answers_checked").len(),
        1,
        "{loaded:?}"
    );
    assert_eq!(compared(&path), 0);
}

#[test]
fn whatever_the_verdict_was_reached_with_changing_compares_again() {
    let dir = Dir::new();
    let path = dir.model("tiny-conv-open");
    assert_eq!(compared(&path), 1);
    for name in ["engine", "onnxruntime", "macos", "chip", "entries"] {
        let text = std::fs::read_to_string(marker(&dir.0)).expect("marker");
        std::fs::write(marker(&dir.0), changed(&text, name)).expect("marker");
        assert_eq!(compared(&path), 1, "{name}");
        assert_eq!(compared(&path), 0, "{name}");
    }
}

/// An entry removed and compiled anew under the same name is a new graph.
#[test]
fn a_graph_compiled_again_under_the_same_name_is_compared() {
    let dir = Dir::new();
    let path = dir.model("tiny-conv-open");
    assert_eq!(compared(&path), 1);
    let kept = marker(&dir.0);
    for entry in std::fs::read_dir(kept.parent().expect("folder")).expect("list") {
        let entry = entry.expect("entry").path();
        if entry.is_dir() {
            std::fs::remove_dir_all(entry).expect("remove");
        }
    }
    assert_eq!(compared(&path), 1);
}

#[test]
fn a_refusal_is_asked_again_when_the_system_changes() {
    let dir = Dir::new();
    let path = dir.model("tiny-conv-open");
    let mut request = Request::new(&path, "sha256:open", false);
    request.unpinned = true;
    let refused = load_with(&path, &request).expect("cpu fallback");
    assert_eq!(refused.backend(), "cpu");
    let text = std::fs::read_to_string(marker(&dir.0)).expect("marker");
    assert!(text.starts_with("differs"), "{text}");
    std::fs::write(marker(&dir.0), changed(&text, "macos")).expect("marker");
    assert_eq!(compared(&path), 1);
}

fn folder(dir: &Path, digest: &str) -> std::path::PathBuf {
    dir.join(format!(".coreml-{digest}/static-3x16x16"))
}

/// The keys ONNX Runtime has compiled graphs under.
fn keys(dir: &Path) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(folder(dir, "open"))
        .expect("list")
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    found.sort();
    found
}

/// A load killed before its comparison leaves a graph nobody has judged. A
/// later verdict, reached at another path, must not cover it.
#[test]
fn a_graph_that_was_never_compared_gets_no_verdict() {
    let (first, second) = (Dir::new(), Dir::new());
    let path = first.model("tiny-conv-open");
    assert_eq!(compared(&path), 1);
    let unjudged = keys(&first.0);
    std::fs::remove_file(marker(&first.0)).expect("as if never compared");
    let moved = second.0.join("moved");
    std::fs::rename(&first.0, &moved).expect("move");
    assert_eq!(compared(&moved.join("model.onnx")), 1);
    let listed = std::fs::read_to_string(marker(&moved)).expect("marker");
    assert!(!listed.contains(&unjudged[0]), "{unjudged:?} in {listed}");
    assert!(!keys(&moved).contains(&unjudged[0]));
    std::fs::rename(&moved, &first.0).expect("move back");
    assert_eq!(compared(&path), 1);
}

#[test]
fn a_comparison_that_fails_leaves_no_graph_behind() {
    let dir = Dir::new();
    let path = dir.model("tiny-conv-nan");
    load(&path, "sha256:nan", false).expect("cpu fallback");
    let left: Vec<_> = std::fs::read_dir(dir.0.join(".coreml-nan"))
        .expect("list")
        .flatten()
        .map(|entry| entry.file_name())
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

/// What a killed load was building is removed once nothing can be at work on it.
#[test]
fn an_abandoned_build_is_swept_away() {
    let dir = Dir::new();
    let path = dir.model("tiny-conv-open");
    let old = dir.0.join(".coreml-open/static-3x16x16.new-old");
    let young = dir.0.join(".coreml-open/static-3x16x16.new-young");
    for work in [&old, &young] {
        std::fs::create_dir_all(work).expect("work");
    }
    age(&old);
    assert_eq!(compared(&path), 1);
    assert!(!old.exists() && young.is_dir());
}

/// Also by a load that only takes what was judged. A link is not a folder of
/// this engine's and nothing behind it is touched.
#[test]
fn every_load_sweeps_what_a_killed_one_left() {
    let dir = Dir::new();
    let path = dir.model("tiny-conv-open");
    assert_eq!(compared(&path), 1);
    let cache = dir.0.join(".coreml-open");
    let old = cache.join("static-3x32x32.new-old");
    let elsewhere = dir.0.join("elsewhere");
    for folder in [&old, &elsewhere] {
        std::fs::create_dir_all(folder.join("key/part")).expect("folder");
        age(folder);
    }
    let link = cache.join("static-3x16x16.new-link");
    std::os::unix::fs::symlink(&elsewhere, &link).expect("link");
    // The link itself as old as the folders: only `touch -h` can say so.
    let aged = std::process::Command::new("touch")
        .args(["-h", "-t", "202001010000"])
        .arg(&link)
        .status()
        .expect("touch");
    assert!(aged.success());
    assert_eq!(compared(&path), 0);
    assert!(!old.exists(), "swept");
    assert!(link.exists() && elsewhere.join("key/part").is_dir());
}

fn age(folder: &Path) {
    let past = std::time::SystemTime::now() - std::time::Duration::from_hours(2);
    std::fs::File::open(folder)
        .and_then(|folder| folder.set_modified(past))
        .expect("age");
}

/// A disk image of its own, so that filling it touches nothing else.
struct SmallDisk(std::path::PathBuf);

impl SmallDisk {
    fn new() -> Self {
        let dir = Dir::new();
        let root = dir.0.clone();
        std::mem::forget(dir);
        std::fs::create_dir(root.join("mount")).expect("mount point");
        let (image, mount) = (root.join("disk.dmg"), root.join("mount"));
        hdiutil(
            &["create", "-size", "4m", "-fs", "HFS+", "-volname", "small"],
            &image,
        );
        let mount = mount.to_str().expect("utf8").to_owned();
        hdiutil(&["attach", "-nobrowse", "-mountpoint", &mount], &image);
        Self(root)
    }
}

fn hdiutil(arguments: &[&str], last: &Path) {
    let status = std::process::Command::new("hdiutil")
        .args(arguments)
        .arg(last)
        .stdout(std::process::Stdio::null())
        .status()
        .expect("hdiutil");
    assert!(status.success(), "hdiutil {arguments:?}");
}

impl Drop for SmallDisk {
    fn drop(&mut self) {
        let detached = std::process::Command::new("hdiutil")
            .args(["detach", "-force"])
            .arg(self.0.join("mount"))
            .stdout(std::process::Stdio::null())
            .status();
        if detached.is_ok_and(|status| status.success()) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

/// Full before anything is written, and full while `CoreML` writes.
#[test]
fn a_full_disk_is_named_as_the_reason() {
    for room in [0, 2] {
        let disk = SmallDisk::new();
        let path = disk.0.join("mount/model.onnx");
        std::fs::copy(fixture("tiny-conv-a"), &path).expect("model");
        let mut filler = std::fs::File::create(disk.0.join("mount/filler")).expect("filler");
        let mut written = 0;
        while std::io::Write::write_all(&mut filler, &[1; 4096]).is_ok() {
            written += 4096;
        }
        filler.set_len(written - room * 4096).expect("leave room");
        filler.sync_all().expect("on disk");
        let (loaded, events) = capture(|| load(&path, "sha256:full", false));
        assert_eq!(loaded.expect("cpu fallback").backend(), "cpu");
        assert_eq!(
            fields(&events, "coreml_session_failed")[0]["reason"],
            "disk_full",
            "{room} blocks free"
        );
    }
}
