// Copyright (c) 2026 Torviello.
//! A download that fails writes one warn line with a plain reason, and no address.

use super::*;
use crate::acquisition::{JobRequest, JobRuntime, Source, run_job};

/// Runs one job from `url` to its end; gives its code and what was logged.
async fn failed(url: String) -> (Option<&'static str>, String) {
    let fixture = Fixture::new(b"model bytes", 1024, 4);
    let log_path = fixture.root.join("log");
    let sink = Arc::new(std::fs::File::create(&log_path).expect("log file"));
    let subscriber = tracing_subscriber::fmt().json().with_writer(sink).finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    let acquisition = &fixture.acquisition;
    let runtime = JobRuntime {
        store: Arc::clone(&acquisition.store),
        permits: Arc::clone(&acquisition.permits),
        client: acquisition.client.clone(),
        limits: std::time::Duration::from_secs(2).into(),
        history: acquisition.history(),
    };
    let request = JobRequest {
        model_id: "demo".to_owned(),
        source: Source::Https(url),
        expected: format!("sha256:{}", sha256_hex(b"model bytes")),
    };
    let job = super::download::job();
    run_job(runtime, request, Arc::clone(&job)).await;
    let code = job.read().await.error_code;
    let log = std::fs::read_to_string(&log_path).expect("log");
    let _ = std::fs::remove_dir_all(&fixture.root);
    (code, log)
}

#[tokio::test]
async fn a_failed_download_is_logged_once_with_a_plain_reason_and_no_address() {
    let cases = [
        (
            "http://127.0.0.1:1/model?token=secret".to_owned(),
            "network",
            "model.source_unreachable",
        ),
        (
            super::download::serve(b"gone", "404 Not Found"),
            "status",
            "model.source_unavailable",
        ),
        (
            super::download::serve(b"other bytes", "200 OK"),
            "digest",
            "model.digest_mismatch",
        ),
    ];
    for (url, reason, code) in cases {
        let (got, log) = failed(url).await;
        assert_eq!(got, Some(code), "{reason}: {log}");
        let lines: Vec<serde_json::Value> = log
            .lines()
            .filter(|line| line.contains("download_failed"))
            .map(|line| serde_json::from_str(line).expect("json"))
            .collect();
        assert_eq!(lines.len(), 1, "{log}");
        assert_eq!(lines[0]["level"], "WARN");
        assert_eq!(lines[0]["fields"]["model_id"], "demo");
        assert_eq!(lines[0]["fields"]["reason"], reason);
        assert!(
            !log.contains("127.0.0.1") && !log.contains("secret"),
            "{log}"
        );
    }
}

/// The reasons that no real source can be made to give here.
#[test]
fn a_failed_job_names_a_plain_reason_for_every_code() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("runtime");
    for (error, word, message) in [
        (AppError::StorageFull, "disk", "not enough disk space"),
        (AppError::ModelTooLarge, "size", "model acquisition failed"),
        (AppError::Timeout, "timeout", "model acquisition failed"),
        (AppError::Internal, "other", "model acquisition failed"),
    ] {
        let job = super::download::job();
        let (history, code) = (
            crate::acquisition::history::History::default(),
            error.code(),
        );
        let ((), events) = crate::runtime::test_support::capture(|| {
            runtime.block_on(crate::acquisition::fail(&job, &history, code));
        });
        assert_eq!(events[0]["fields"]["reason"], word, "{events:?}");
        let said = runtime.block_on(job.read()).safe_message;
        assert_eq!(said, Some(message));
    }
}
