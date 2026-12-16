// Copyright (c) 2026 Torviello.
//! T-LOG-02: hashing an asset logs one `asset_digest` at debug with the model,
//! bytes, micros and phase, and nothing that names the file. In its own test
//! binary: in the library's unit-test binary other tests hash assets on
//! parallel threads, and the thread-scoped subscriber missed the event.

use torviello_engine::asset::{digest_asset, digest_file};

#[test]
fn hashing_an_asset_logs_asset_digest_at_debug_without_the_path() {
    // T-LOG-02: model, bytes, micros and phase; nothing that names the file.
    #[derive(Clone, Default)]
    struct Sink(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
    impl std::io::Write for Sink {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().expect("sink").extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let root = std::env::temp_dir().join(format!("torviello-digest-log-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("root");
    let path = root.join("secret-file-name.bin");
    std::fs::write(&path, b"asset").expect("write");
    let sink = Sink::default();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_max_level(tracing::Level::DEBUG)
        .with_writer({
            let sink = sink.clone();
            move || sink.clone()
        })
        .finish();
    let digest = tracing::subscriber::with_default(subscriber, || {
        digest_asset(&path, "demo", "load").expect("digest")
    });
    assert_eq!(digest, digest_file(&path).expect("digest"));
    let text = String::from_utf8(sink.0.lock().expect("sink").clone()).expect("utf8");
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
    #[derive(Clone, Default)]
    struct Sink(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
    impl std::io::Write for Sink {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().expect("sink").extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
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
    let sink = Sink::default();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_max_level(tracing::Level::DEBUG)
        .with_writer({
            let sink = sink.clone();
            move || sink.clone()
        })
        .finish();
    let reused = tracing::subscriber::with_default(subscriber, || {
        store
            .digest_for_load(&path, "demo", true)
            .expect("second load reuses")
    });
    assert_eq!(reused.0, digest);
    let text = String::from_utf8(sink.0.lock().expect("sink").clone()).expect("utf8");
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
