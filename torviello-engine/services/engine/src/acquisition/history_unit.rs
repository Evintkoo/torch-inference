// Copyright (c) 2026 Torviello.
//! Durable history against a real `SQLite` file: the save/latest round trip,
//! percent derivation, unknown-code mapping, and a store that cannot save.

use std::sync::Arc;

use super::{DownloadJob, History};
use crate::acquisition::DownloadState;
use crate::persistence::{AuditStore, JobRecord};

fn job(task: &str, state: DownloadState, transferred: u64, total: u64) -> DownloadJob {
    DownloadJob {
        task_id: task.to_owned(),
        model_id: "demo".to_owned(),
        state,
        bytes_transferred: transferred,
        bytes_total: total,
        percent: 0.0,
        error_code: None,
        safe_message: None,
        started_at: "2026-01-01T00:00:00Z".to_owned(),
        finished_at: None,
    }
}

async fn open() -> (AuditStore, std::path::PathBuf) {
    let root = std::env::temp_dir().join(format!("torviello-history-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("temp");
    let store = AuditStore::new(format!("sqlite://{}/engine.db", root.display()), 7);
    store.initialize().await.expect("initialize");
    (store, root)
}

#[tokio::test]
async fn a_saved_job_comes_back_with_its_progress_and_error_code() {
    let (store, root) = open().await;
    let history = History::durable(store);
    let mut failed = job("task-1", DownloadState::Failed, 5, 10);
    failed.error_code = Some("model.digest_mismatch");
    failed.finished_at = Some("2026-01-01T00:00:09Z".to_owned());
    history.save(&failed).await;

    let back = history.latest("demo").await.expect("saved job");
    assert_eq!(back.task_id, "task-1");
    assert_eq!(back.state, DownloadState::Failed);
    assert_eq!((back.bytes_transferred, back.bytes_total), (5, 10));
    assert!((back.percent - 50.0).abs() < f64::EPSILON);
    assert_eq!(back.error_code, Some("model.digest_mismatch"));
    assert_eq!(back.safe_message, Some("model acquisition failed"));
    assert_eq!(back.finished_at.as_deref(), Some("2026-01-01T00:00:09Z"));
    assert!(history.latest("other").await.is_none());
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_download_that_ran_out_of_time_keeps_its_reason() {
    let (store, root) = open().await;
    let history = History::durable(store);
    let mut failed = job("task-1", DownloadState::Failed, 5, 10);
    failed.error_code = Some("timeout");
    history.save(&failed).await;
    let back = history.latest("demo").await.expect("saved job");
    assert_eq!(back.error_code, Some("timeout"));
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_forgotten_model_has_no_job_left() {
    let (store, root) = open().await;
    let history = History::durable(store);
    history
        .save(&job("t-old", DownloadState::Ready, 7, 7))
        .await;
    history.forget("other").await;
    assert!(history.latest("demo").await.is_some());
    history.forget("demo").await;
    assert!(history.latest("demo").await.is_none());
    History::default().forget("demo").await;
    // A store that cannot be used only warns.
    let closed = AuditStore::new("sqlite:///nowhere/engine.db".to_owned(), 7);
    History::durable(closed).forget("demo").await;
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn percent_is_zero_without_a_total_and_full_when_ready() {
    let (store, root) = open().await;
    let history = History::durable(store);
    history
        .save(&job("t-open", DownloadState::Downloading, 7, 0))
        .await;
    let open = history.latest("demo").await.expect("job");
    assert!(open.percent.abs() < f64::EPSILON, "{}", open.percent);

    let mut ready = job("t-ready", DownloadState::Ready, 7, 0);
    ready.started_at = "2026-01-02T00:00:00Z".to_owned();
    history.save(&ready).await;
    let done = history.latest("demo").await.expect("job");
    assert_eq!(done.task_id, "t-ready");
    assert!((done.percent - 100.0).abs() < f64::EPSILON);
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn an_unknown_stored_error_code_is_reported_as_internal() {
    let (store, root) = open().await;
    store
        .save_job(&JobRecord {
            task_id: "t-odd".to_owned(),
            model_id: "demo".to_owned(),
            state: "failed".to_owned(),
            bytes_transferred: 0,
            bytes_total: 0,
            error_code: Some("something.from.a.newer.build".to_owned()),
            started_at: "2026-01-01T00:00:00Z".to_owned(),
            finished_at: None,
        })
        .await
        .expect("save");
    let back = History::durable(store).latest("demo").await.expect("job");
    assert_eq!(back.error_code, Some("internal"));
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_store_that_cannot_save_logs_and_never_fails_the_download() {
    let log_path = std::env::temp_dir().join(format!("torviello-log-{}", uuid::Uuid::new_v4()));
    let sink = Arc::new(std::fs::File::create(&log_path).expect("log file"));
    let subscriber = tracing_subscriber::fmt()
        .with_writer(sink)
        .with_ansi(false)
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    // Never initialised, so every query reports the store as unavailable.
    let history = History::durable(AuditStore::new("sqlite:///nonexistent/engine.db", 7));
    history
        .save(&job("t-lost", DownloadState::Queued, 0, 0))
        .await;
    assert!(history.latest("demo").await.is_none());
    let log = std::fs::read_to_string(&log_path).expect("log");
    let _ = std::fs::remove_file(&log_path);
    assert!(log.contains("job_history_failed"), "{log}");
}

/// A final state is never readable before it is durable: the first time a
/// reader sees the job settled, the stored row already says the same, so a
/// kill at that instant cannot turn `ready` into `model.interrupted`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_settled_job_is_durable_before_any_reader_can_see_it() {
    for (bytes, expected) in [
        (&b"model bytes"[..], DownloadState::Ready),
        (&b"model bytez"[..], DownloadState::Failed),
    ] {
        let (audit, root) = open().await;
        let history = History::durable(audit);
        let assets = Arc::new(crate::asset::AssetStore::new(&root, 1024).expect("assets"));
        std::fs::write(root.join("demo.bin"), bytes).expect("source");
        let tracked = Arc::new(tokio::sync::RwLock::new(job(
            "task-1",
            DownloadState::Queued,
            0,
            0,
        )));
        let runtime = crate::acquisition::JobRuntime {
            store: assets,
            permits: Arc::new(tokio::sync::Semaphore::new(1)),
            client: reqwest::Client::new(),
            limits: std::time::Duration::from_secs(2).into(),
            history: history.clone(),
        };
        let request = crate::acquisition::JobRequest {
            model_id: "demo".to_owned(),
            source: crate::acquisition::Source::Local("demo.bin".to_owned()),
            expected: crate::model::sha256_hex(b"model bytes"),
        };
        let running = tokio::spawn(crate::acquisition::run_job(
            runtime,
            request,
            Arc::clone(&tracked),
        ));
        let seen = loop {
            let state = tracked.read().await.state;
            if matches!(state, DownloadState::Ready | DownloadState::Failed) {
                break state;
            }
            tokio::task::yield_now().await;
        };
        let stored = history.latest("demo").await.expect("stored job").state;
        assert_eq!(seen, expected);
        assert_eq!(stored, seen, "the visible state must already be stored");
        running.await.expect("job task");
        std::fs::remove_dir_all(root).expect("cleanup");
    }
}
