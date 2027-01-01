// Copyright (c) 2026 Torviello.
//! What surrounds the compiling, on every system: what is kept, judged and
//! swept. `CoreML` compiles only on macOS, so sessions on the processor stand in
//! for its graphs here, real ones over real files, each with an entry on disk as
//! ONNX Runtime leaves it.
use std::cell::Cell;
use std::path::{Path, PathBuf};

use ort::session::Session;

use super::tests::{Dir, fixture, spec};
use super::{Request, obtain, pins};
use crate::runtime::ImageSpec;
use crate::runtime::onnx::environment;
use crate::runtime::test_support::capture;

/// How many graphs were compiled, each under a key of its own.
static KEYS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

struct Load {
    built: Result<(), &'static str>,
    compiled: usize,
    events: Vec<serde_json::Value>,
}

impl Load {
    fn count(&self, name: &str) -> usize {
        self.field(name, "event").len()
    }

    fn field(&self, name: &str, key: &str) -> Vec<serde_json::Value> {
        self.events
            .iter()
            .map(|event| &event["fields"])
            .filter(|fields| fields["event"] == name)
            .map(|fields| fields[key].clone())
            .collect()
    }
}

/// Load `asset` of `dir`, where "compiling" gives the graph of `graph`.
fn load(dir: &Dir, asset: &str, graph: Result<&str, &'static str>) -> Load {
    load_compiling(dir, asset, graph, false)
}

/// As [`load`]; `more` for a compile that writes another entry every time.
fn load_compiling(dir: &Dir, asset: &str, graph: Result<&str, &'static str>, more: bool) -> Load {
    let path = dir.model(asset);
    let environment = environment().expect("environment");
    let request = Request::new(&path, "sha256:flow", false);
    let record = spec();
    let image = ImageSpec {
        channels: record.input_channels,
        height: record.input_height,
        width: record.input_width,
    };
    let compiled = Cell::new(0);
    let compile = |folder: &Path| {
        compiled.set(compiled.get() + 1);
        let graph = graph?;
        // The key follows the model's path, so a reused graph adds none.
        if more || super::cache::entries(folder).is_empty() {
            let key = KEYS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            std::fs::create_dir_all(folder.join(key.to_string()).join("part")).expect("entry");
        }
        Session::builder(&environment)
            .expect("builder")
            .commit_from_file(fixture(graph))
            .map_err(|_| "provider_rejected")
    };
    let (built, events) =
        capture(|| obtain(&environment, "tiny", &path, &request, image, &compile).map(|_| ()));
    Load {
        built,
        compiled: compiled.get(),
        events,
    }
}

fn cache(dir: &Dir) -> PathBuf {
    dir.0.join(".coreml-flow")
}

fn marker(dir: &Dir) -> String {
    std::fs::read_to_string(cache(dir).join("static-3x16x16/answers")).expect("marker")
}

#[test]
fn what_was_judged_is_used_again_without_a_comparison() {
    let dir = Dir::new();
    let first = load(&dir, "tiny-conv-a", Ok("tiny-conv-a"));
    assert_eq!(first.built, Ok(()));
    assert_eq!(first.count("coreml_answers_checked"), 1);
    assert_eq!(first.field("coreml_session_ready", "cache_hit"), [false]);
    assert!(marker(&dir).starts_with("agrees"));
    let again = load(&dir, "tiny-conv-a", Ok("tiny-conv-a"));
    assert_eq!((again.built, again.compiled), (Ok(()), 1));
    assert_eq!(again.count("coreml_answers_checked"), 0);
    assert_eq!(again.field("coreml_session_ready", "cache_hit"), [true]);
}

#[test]
fn a_graph_that_appears_beside_a_verdict_is_compared() {
    let dir = Dir::new();
    assert_eq!(load(&dir, "tiny-conv-a", Ok("tiny-conv-a")).built, Ok(()));
    // As after a move: the next compile writes under another key.
    let folder = cache(&dir).join("static-3x16x16");
    let listed = marker(&dir);
    let old = super::cache::entries(&folder);
    let key = old[0].split('/').next().expect("key");
    std::fs::rename(folder.join(key), folder.join("moved")).expect("rename");
    std::fs::write(
        folder.join("answers"),
        listed.replace(&old[0], "moved/part"),
    )
    .expect("marker");
    std::fs::rename(folder.join("moved"), folder.join(key)).expect("back");
    let next = load(&dir, "tiny-conv-a", Ok("tiny-conv-a"));
    assert_eq!(next.built, Ok(()));
    assert_eq!(next.count("coreml_answers_checked"), 1, "{:?}", next.events);
}

#[test]
fn a_graph_that_answers_differently_is_refused_and_stays_refused() {
    let dir = Dir::new();
    let first = load(&dir, "tiny-conv-a", Ok("tiny-conv-b"));
    assert_eq!(first.built, Err("answers_differ"));
    assert!(marker(&dir).starts_with("differs"));
    let again = load(&dir, "tiny-conv-a", Ok("tiny-conv-a"));
    assert_eq!((again.built, again.compiled), (Err("answers_differ"), 0));
}

#[test]
fn a_build_or_a_comparison_that_fails_publishes_nothing() {
    for (asset, graph, reason) in [
        ("tiny-conv-a", Err("provider_rejected"), "provider_rejected"),
        ("tiny-conv-nan", Ok("tiny-conv-nan"), "check_failed"),
    ] {
        let dir = Dir::new();
        assert_eq!(load(&dir, asset, graph).built, Err(reason));
        let left = std::fs::read_dir(cache(&dir)).expect("cache").count();
        assert_eq!(left, 0, "{reason}");
    }
}

fn age(folder: &Path) {
    let past = std::time::SystemTime::now() - std::time::Duration::from_hours(2);
    std::fs::File::open(folder)
        .and_then(|folder| folder.set_modified(past))
        .expect("age");
}

/// Every load clears what 1.3.0 compiled and what a killed load left, also one
/// that only takes what was judged.
#[test]
fn every_load_clears_what_is_of_no_use_any_more() {
    let dir = Dir::new();
    assert_eq!(load(&dir, "tiny-conv-a", Ok("tiny-conv-a")).built, Ok(()));
    let cache = cache(&dir);
    let older_version = cache.join("13804402092009355494/0_dynamic_nn");
    let old = cache.join("static-3x32x32.new-old");
    let young = cache.join("static-3x16x16.new-young");
    let kept = cache.join("kept");
    for folder in [&older_version, &old, &young, &kept] {
        std::fs::create_dir_all(folder).expect("folder");
    }
    age(&old);
    let next = load(&dir, "tiny-conv-a", Ok("tiny-conv-a"));
    assert_eq!(next.count("coreml_answers_checked"), 0);
    assert_eq!(next.field("coreml_old_cache_removed", "entries"), [1]);
    assert!(!cache.join("13804402092009355494").exists() && !old.exists());
    assert!(young.is_dir() && kept.is_dir());
}

/// A link is not a folder of this engine's: nothing behind it is touched.
#[cfg(unix)]
#[test]
fn the_sweep_follows_no_link() {
    let dir = Dir::new();
    let elsewhere = dir.0.join("elsewhere");
    std::fs::create_dir_all(elsewhere.join("key/part")).expect("folder");
    std::fs::create_dir_all(cache(&dir)).expect("cache");
    let link = cache(&dir).join("static-3x16x16.new-link");
    std::os::unix::fs::symlink(&elsewhere, &link).expect("link");
    // The link itself as old as an abandoned folder: only `touch -h` can say so.
    let aged = std::process::Command::new("touch")
        .args(["-h", "-t", "202001010000"])
        .arg(&link)
        .status()
        .expect("touch");
    assert!(aged.success());
    assert_eq!(load(&dir, "tiny-conv-a", Ok("tiny-conv-a")).built, Ok(()));
    assert!(link.exists() && elsewhere.join("key/part").is_dir());
}

#[test]
fn a_graph_that_a_reuse_writes_anew_is_compared() {
    let dir = Dir::new();
    assert_eq!(load(&dir, "tiny-conv-a", Ok("tiny-conv-a")).built, Ok(()));
    let next = load_compiling(&dir, "tiny-conv-a", Ok("tiny-conv-a"), true);
    assert_eq!(next.built, Ok(()));
    assert_eq!(next.field("coreml_session_ready", "cache_hit"), [false]);
    assert_eq!(next.count("coreml_answers_checked"), 1);
}

#[test]
fn a_marker_or_a_folder_that_cannot_be_used_is_no_verdict() {
    let dir = Dir::new();
    let cache = cache(&dir);
    std::fs::create_dir_all(cache.join("key/part")).expect("entry");
    std::fs::write(cache.join("answers"), "maybe\nentries key/part").expect("marker");
    assert!(super::cache::verdict(&cache).is_none());
    assert!(!super::cache::disk_full(Path::new("no-such-folder/x")));
    // A build that is gone takes the place of nothing.
    super::cache::publish(&dir.0.join("gone"), &cache);
    assert!(!cache.exists());
}

/// The sizes are fixed by name, and one name cannot stand for two sizes.
#[test]
fn open_sizes_are_pinned_by_name_or_not_at_all() {
    let environment = environment().expect("environment");
    let of = |name, sizes| pins(&environment, &fixture(name), sizes);
    assert!(of("tiny-conv-open", [1, 3, 16, 16]).is_some());
    assert!(of("tiny-conv-unnamed", [1, 3, 16, 16]).is_none());
    assert!(of("tiny-conv-square", [1, 3, 16, 8]).is_none());
}
