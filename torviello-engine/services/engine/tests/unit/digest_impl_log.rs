// Copyright (c) 2026 Torviello.
//! T-HASH-01 and T-LOG-01: the engine announces its SHA-256 backend once at
//! startup as an info `digest_impl` event, and on a CPU with SHA instructions
//! that backend is the hardware one. In its own test binary so the
//! thread-scoped subscriber sees the event.

use torviello_engine::asset::{announce_digest, digest_backend};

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

#[test]
fn startup_announces_the_digest_backend_at_info() {
    // T-LOG-01: one info event with the algorithm and the backend, no other fields.
    let sink = Sink::default();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_max_level(tracing::Level::INFO)
        .with_writer({
            let sink = sink.clone();
            move || sink.clone()
        })
        .finish();
    tracing::subscriber::with_default(subscriber, announce_digest);
    let text = String::from_utf8(sink.0.lock().expect("sink").clone()).expect("utf8");
    let events: Vec<serde_json::Value> = text
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("json"))
        .filter(|record| record["fields"]["event"] == "digest_impl")
        .collect();
    assert_eq!(events.len(), 1, "{text}");
    assert_eq!(events[0]["level"], "INFO");
    let fields = events[0]["fields"].as_object().expect("fields");
    assert_eq!(fields["algorithm"], "sha256");
    assert_eq!(fields["backend"], digest_backend());
    let mut names: Vec<&str> = fields.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["algorithm", "backend", "event"]);
}

#[test]
fn a_cpu_with_sha_instructions_uses_the_hardware_backend() {
    // T-HASH-01: Apple silicon always has the SHA-2 extension; on x86 it needs SHA-NI.
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    assert_eq!(digest_backend(), "hardware");
    #[cfg(target_arch = "x86_64")]
    assert_eq!(
        digest_backend(),
        if is_x86_feature_detected!("sha") && is_x86_feature_detected!("sse4.1") {
            "hardware"
        } else {
            "software"
        }
    );
    assert!(matches!(digest_backend(), "hardware" | "software"));
}
