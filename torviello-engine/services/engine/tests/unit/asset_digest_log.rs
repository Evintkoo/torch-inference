// Copyright (c) 2026 Torviello.
//! T-LOG-02: hashing an asset logs one `asset_digest` at debug with the model,
//! bytes, micros and phase, and nothing that names the file. In its own test
//! binary: in the library's unit-test binary other tests hash assets on
//! parallel threads, and the thread-scoped subscriber missed the event.

use torviello_engine::asset::{digest_asset, digest_file};

use std::sync::{Mutex, MutexGuard, OnceLock};

// One process-wide subscriber and one test at a time. A per-thread subscriber
// (`with_default`) races when both tests reach the same callsite concurrently:
// a thread with no subscriber can cache the callsite as disabled, and the
// other test then sees no event (left: 0, right: 1 on CI). A global default
// is enabled on every thread, and the lock keeps the two tests' events apart.
static LOG: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static SERIAL: Mutex<()> = Mutex::new(());

struct Sink;
impl std::io::Write for Sink {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        LOG.lock().expect("log").extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Install the global subscriber once and hold the test lock until dropped.
fn serialized() -> MutexGuard<'static, ()> {
    static INIT: OnceLock<()> = OnceLock::new();
    INIT.get_or_init(|| {
        let subscriber = tracing_subscriber::fmt()
            .json()
            .with_max_level(tracing::Level::DEBUG)
            .with_writer(|| Sink)
            .finish();
        tracing::subscriber::set_global_default(subscriber).expect("global subscriber");
    });
    SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Forget everything logged so far (setup noise) before the measured call.
fn start_capture() {
    LOG.lock().expect("log").clear();
}

fn captured() -> String {
    String::from_utf8(LOG.lock().expect("log").clone()).expect("utf8")
}

#[test]
fn hashing_an_asset_logs_asset_digest_at_debug_without_the_path() {
    // T-LOG-02: model, bytes, micros and phase; nothing that names the file.
    let _serial = serialized();
    let root = std::env::temp_dir().join(format!("torviello-digest-log-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("root");
    let path = root.join("secret-file-name.bin");
    std::fs::write(&path, b"asset").expect("write");
    start_capture();
    let digest = digest_asset(&path, "demo", "load").expect("digest");
    assert_eq!(digest, digest_file(&path).expect("digest"));
    let text = captured();
    let events: Vec<serde_json::Value> = text
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("json"))
        .filter(|record| record["fields"]["event"] == "asset_digest")
        .collect();
    assert_eq!(events.len(), 1, "{text}");
    assert_eq!(events[0]["level"], "DEBUG");
    let fields = &events[0]["fields"];
    assert_eq!(fields["model_id"], "demo");
    assert_eq!(fields["bytes"], 5);
    assert_eq!(fields["phase"], "load");
    assert!(fields["micros"].is_u64());
    assert!(!text.contains("secret-file-name"), "{text}");
}

#[test]
fn a_reused_digest_logs_asset_digest_reused_at_debug_without_the_path() {
    // T-DCACHE-04: model, bytes and phase; nothing that names the file.
    let _serial = serialized();
    let root =
        std::env::temp_dir().join(format!("torviello-digest-reuse-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("root");
    std::fs::write(root.join("secret-source-name.bin"), b"asset").expect("write");
    let store = torviello_engine::asset::AssetStore::new(&root, 1_024).expect("store");
    let digest = digest_file(&root.join("secret-source-name.bin"))
        .expect("digest")
        .0;
    let staging = store
        .copy_local_to_staging("secret-source-name.bin", "task-demo")
        .expect("staging");
    store.commit(&staging, "demo", &digest).expect("commit");
    let (path, _) = store.ready_asset("demo").expect("ready");
    std::fs::File::options()
        .write(true)
        .open(&path)
        .expect("open")
        .set_modified(std::time::SystemTime::now() - std::time::Duration::from_mins(1))
        .expect("backdate");
    store
        .digest_for_load(&path, "demo", true)
        .expect("first load hashes");
    start_capture();
    let reused = store
        .digest_for_load(&path, "demo", true)
        .expect("second load reuses");
    assert_eq!(reused.0, digest);
    let text = captured();
    let events: Vec<serde_json::Value> = text
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("json"))
        .collect();
    let reuse: Vec<_> = events
        .iter()
        .filter(|e| e["fields"]["event"] == "asset_digest_reused")
        .collect();
    assert_eq!(reuse.len(), 1, "{text}");
    assert!(
        events
            .iter()
            .all(|e| e["fields"]["event"] != "asset_digest"),
        "{text}"
    );
    assert_eq!(reuse[0]["level"], "DEBUG");
    assert_eq!(reuse[0]["fields"]["model_id"], "demo");
    assert_eq!(reuse[0]["fields"]["bytes"], 5);
    assert_eq!(reuse[0]["fields"]["phase"], "load");
    assert!(
        !text.contains("secret-source-name") && !text.contains("asset.bin"),
        "{text}"
    );
}
