// Copyright (c) 2026 Torviello.
#[cfg(feature = "torchscript")]
#[path = "../support/engine_classify.rs"]
mod engine_classify;
#[cfg(feature = "torchscript")]
#[path = "../support/engine_classify_request.rs"]
mod engine_classify_request;
#[path = "../support/engine_config.rs"]
mod engine_config;
#[path = "../support/engine_load.rs"]
mod engine_load;

use torviello_engine::error::AppError;
use torviello_engine::persistence::{
    AuditBegin, AuditStore, JobRecord, connect, purge_older_than, used_bytes,
};

fn database_url(name: &str) -> (std::path::PathBuf, String) {
    let root = std::env::temp_dir().join(format!("torviello-persistence-{name}"));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("temp");
    let url = format!("sqlite://{}/engine.db", root.display());
    (root, url)
}

#[tokio::test]
async fn audit_store_migrates_and_records_actions() {
    let (root, url) = database_url("records");
    let store = AuditStore::new(url.clone(), 7);
    store.initialize().await.expect("initialize");
    store
        .record("load", "alice", "resnet18")
        .await
        .expect("record");

    let pool = connect(&url).await.expect("connect");
    let row: (String, String, String, String) =
        sqlx::query_as("SELECT action, actor, model_id, outcome FROM audit_event")
            .fetch_one(&pool)
            .await
            .expect("audit row");
    assert_eq!(
        row,
        (
            "load".to_owned(),
            "alice".to_owned(),
            "resnet18".to_owned(),
            "success".to_owned()
        )
    );
    pool.close().await;
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[tokio::test]
async fn audit_context_and_outcome_are_recorded_before_completion() {
    let (root, url) = database_url("context");
    let store = AuditStore::new(url.clone(), 7);
    store.initialize().await.expect("initialize");
    let id = store
        .begin(AuditBegin {
            action: "inference",
            actor: "user-1",
            model_id: "resnet18",
            request_id: "request-1",
            org_id: Some("org-1"),
            jti: Some("jti-1"),
        })
        .await
        .expect("begin");

    let pool = connect(&url).await.expect("connect");
    let pending: (String, String, Option<String>, Option<String>, String) = sqlx::query_as(
        "SELECT request_id, outcome, org_id, jti, actor FROM audit_event WHERE id = ?1",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .expect("pending row");
    assert_eq!(
        pending,
        (
            "request-1".to_owned(),
            "pending".to_owned(),
            Some("org-1".to_owned()),
            Some("jti-1".to_owned()),
            "user-1".to_owned()
        )
    );

    store.finish(id, Some("internal")).await.expect("finish");
    let finished: (String, Option<String>) =
        sqlx::query_as("SELECT outcome, error_code FROM audit_event WHERE id = ?1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .expect("finished row");
    assert_eq!(
        finished,
        ("failure".to_owned(), Some("internal".to_owned()))
    );
    store.ping().await.expect("healthy");
    pool.close().await;
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[tokio::test]
async fn uninitialized_audit_store_fails_closed() {
    let store = AuditStore::new("sqlite://data/engine.db", 7);
    assert!(matches!(
        store.record("load", "alice", "resnet18").await,
        Err(AppError::Unavailable)
    ));
}

#[tokio::test]
async fn broken_database_fails_closed() {
    let store = AuditStore::new("sqlite:///dev/null/engine.db", 7);
    assert!(matches!(
        store.initialize().await,
        Err(AppError::Unavailable)
    ));
}

#[tokio::test]
async fn retention_purges_expired_audit_rows() {
    let (root, url) = database_url("retention");
    let store = AuditStore::new(url.clone(), 7);
    store.initialize().await.expect("initialize");

    let pool = connect(&url).await.expect("connect");
    sqlx::query(
        "INSERT INTO audit_event (action, actor, model_id, created_at) \
         VALUES ('load', 'alice', 'resnet18', datetime('now', '-10 days'))",
    )
    .execute(&pool)
    .await
    .expect("old row");
    sqlx::query(
        "INSERT INTO audit_event (action, actor, model_id) VALUES ('load', 'alice', 'resnet18')",
    )
    .execute(&pool)
    .await
    .expect("recent row");

    purge_older_than(&pool, 7).await.expect("purge");
    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM audit_event")
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(count.0, 1);
    pool.close().await;
    std::fs::remove_dir_all(root).expect("cleanup");
}

fn job(task: &str, model: &str, state: &str, started: &str) -> JobRecord {
    JobRecord {
        task_id: task.to_owned(),
        model_id: model.to_owned(),
        state: state.to_owned(),
        bytes_transferred: 10,
        bytes_total: 20,
        error_code: None,
        started_at: started.to_owned(),
        finished_at: None,
    }
}

#[tokio::test]
async fn job_history_round_trips_and_the_latest_state_wins() {
    let (root, url) = database_url("jobs");
    let store = AuditStore::new(url, 7);
    store.initialize().await.expect("initialize");
    assert!(store.latest_job("demo").await.expect("empty").is_none());
    store
        .save_job(&job("t1", "demo", "downloading", "2026-11-13T00:00:00Z"))
        .await
        .expect("save");
    let mut done = job("t1", "demo", "ready", "2026-11-13T00:00:00Z");
    done.finished_at = Some("2026-11-13T00:00:05Z".to_owned());
    store.save_job(&done).await.expect("update");
    store
        .save_job(&job("t0", "demo", "failed", "2026-11-12T00:00:00Z"))
        .await
        .expect("older");
    let latest = store
        .latest_job("demo")
        .await
        .expect("latest")
        .expect("row");
    assert_eq!(
        (latest.task_id.as_str(), latest.state.as_str()),
        ("t1", "ready")
    );
    assert_eq!(latest.finished_at.as_deref(), Some("2026-11-13T00:00:05Z"));
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[tokio::test]
async fn jobs_in_flight_at_a_crash_are_failed_as_interrupted_on_the_next_start() {
    let (root, url) = database_url("recover");
    let store = AuditStore::new(url.clone(), 7);
    store.initialize().await.expect("initialize");
    for (task, state) in [("a", "downloading"), ("b", "verifying"), ("c", "ready")] {
        store
            .save_job(&job(
                task,
                &format!("model-{task}"),
                state,
                "2026-11-13T00:00:00Z",
            ))
            .await
            .expect("save");
    }
    drop(store);
    let reopened = AuditStore::new(url, 7);
    reopened.initialize().await.expect("restart");
    for (model, state, code) in [
        ("model-a", "failed", Some("model.interrupted")),
        ("model-b", "failed", Some("model.interrupted")),
        ("model-c", "ready", None),
    ] {
        let row = reopened
            .latest_job(model)
            .await
            .expect("row")
            .expect("present");
        assert_eq!(row.state, state, "{model}");
        assert_eq!(row.error_code.as_deref(), code, "{model}");
        assert!(row.finished_at.is_some() || state == "ready" || row.state == "failed");
    }
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[tokio::test]
async fn size_cap_removes_the_oldest_settled_rows_and_keeps_pending_ones() {
    let (root, url) = database_url("cap");
    let cap = 128 * 1024;
    let store = AuditStore::new(url.clone(), 365).with_max_bytes(cap);
    store.initialize().await.expect("initialize");
    let pool = connect(&url).await.expect("connect");
    let padding = "x".repeat(2_000);
    for index in 0..400 {
        sqlx::query(
            "INSERT INTO audit_event (action, actor, model_id, request_id, outcome, created_at) \
             VALUES ('load', 'a', ?1, ?2, ?3, datetime('now', ?4))",
        )
        .bind(&padding)
        .bind(format!("req-{index}"))
        .bind(if index == 0 { "pending" } else { "success" })
        .bind(format!("-{} seconds", 1_000 - index))
        .execute(&pool)
        .await
        .expect("insert");
    }
    assert!(used_bytes(&pool).await.expect("size") > cap);
    store.purge().await.expect("purge");
    assert!(
        used_bytes(&pool).await.expect("size") <= cap,
        "cap enforced"
    );
    let pending: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM audit_event WHERE request_id = 'req-0'")
            .fetch_one(&pool)
            .await
            .expect("count");
    assert_eq!(pending.0, 1, "a pending row is never deleted");
    let newest: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM audit_event WHERE request_id = 'req-399'")
            .fetch_one(&pool)
            .await
            .expect("count");
    assert_eq!(newest.0, 1, "the newest row survives");
    let oldest_settled: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM audit_event WHERE request_id = 'req-1'")
            .fetch_one(&pool)
            .await
            .expect("count");
    assert_eq!(
        oldest_settled.0, 0,
        "the oldest settled row is removed first"
    );
    pool.close().await;
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[tokio::test]
async fn a_corrupt_database_file_fails_initialization_closed() {
    let (root, url) = database_url("corrupt");
    std::fs::write(
        root.join("engine.db"),
        b"this is not a sqlite database at all, just text",
    )
    .expect("write");
    let store = AuditStore::new(url, 7);
    assert!(store.initialize().await.is_err());
    assert!(matches!(store.ping().await, Err(AppError::Unavailable)));
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[cfg(unix)]
#[tokio::test]
async fn a_read_only_directory_fails_initialization_closed() {
    use std::os::unix::fs::PermissionsExt;
    let (root, _) = database_url("readonly");
    let locked = root.join("locked");
    std::fs::create_dir_all(&locked).expect("dir");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).expect("chmod");
    let store = AuditStore::new(format!("sqlite://{}/engine.db", locked.display()), 7);
    let result = store.initialize().await;
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).expect("restore");
    assert!(result.is_err());
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[tokio::test]
async fn settled_jobs_expire_with_retention_and_active_ones_do_not() {
    let (root, url) = database_url("job-retention");
    let store = AuditStore::new(url.clone(), 7);
    store.initialize().await.expect("initialize");
    store
        .save_job(&job("old", "old-model", "ready", "2026-01-01T00:00:00Z"))
        .await
        .expect("save");
    let pool = connect(&url).await.expect("connect");
    sqlx::query("UPDATE acquisition_job SET updated_at = datetime('now', '-30 days')")
        .execute(&pool)
        .await
        .expect("age");
    store.purge().await.expect("purge");
    assert!(
        store
            .latest_job("old-model")
            .await
            .expect("query")
            .is_none()
    );
    pool.close().await;
    std::fs::remove_dir_all(root).expect("cleanup");
}

/// A successful `POST /classify` leaves exactly one audit row for its request,
/// begun and completed with outcome `success` (the handler used to write two).
#[cfg(feature = "torchscript")]
#[tokio::test]
async fn a_successful_classify_leaves_exactly_one_completed_audit_row() {
    use http_body_util::BodyExt;
    use torviello_engine::api::{build_state, router};
    use tower::ServiceExt;

    let (root, url) = database_url("classify-once");
    let mut state = build_state(engine_config::config()).expect("state");
    let store = AuditStore::new(url.clone(), 7);
    store.initialize().await.expect("initialize");
    state.audit = Some(store);
    let app = router(&state);
    engine_load::load(&app, engine_classify::CLASSIFIER).await;

    let mut image = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(24, 24, image::Rgb([9, 8, 7])))
        .write_to(&mut image, image::ImageFormat::Png)
        .expect("png");
    let body = engine_classify::classify_body(&[image.into_inner()]);
    let response = app
        .clone()
        .oneshot(engine_classify_request::classify_request(body))
        .await
        .expect("response");
    assert_eq!(response.status(), 200);
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    let reply: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    let request_id = reply["meta"]["request_id"].as_str().expect("request id");

    let pool = connect(&url).await.expect("connect");
    let rows: Vec<(String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT action, outcome, model_id, error_code FROM audit_event WHERE request_id = ?1",
    )
    .bind(request_id)
    .fetch_all(&pool)
    .await
    .expect("audit rows");
    assert_eq!(
        rows,
        vec![(
            "inference".to_owned(),
            "success".to_owned(),
            engine_classify::CLASSIFIER.to_owned(),
            None
        )]
    );
    let inference: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM audit_event WHERE action = 'inference'")
            .fetch_one(&pool)
            .await
            .expect("count");
    assert_eq!(inference.0, 1, "one inference row in the whole store");
    pool.close().await;
    std::fs::remove_dir_all(root).expect("cleanup");
}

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

/// When the outcome cannot be recorded (here: a real `SQLite` trigger refuses
/// every UPDATE), the action still succeeds, the row stays `pending`, and one
/// `audit_completion_failed` error is logged with the row id.
#[tokio::test]
async fn an_audit_row_that_cannot_be_completed_is_logged_and_stays_pending() {
    use torviello_engine::api::{build_state, router};
    use tower::ServiceExt;

    let (root, url) = database_url("finish-fails");
    let mut state = build_state(engine_config::config()).expect("state");
    let store = AuditStore::new(url.clone(), 7);
    store.initialize().await.expect("initialize");
    state.audit = Some(store);
    let pool = connect(&url).await.expect("connect");
    sqlx::query(
        "CREATE TRIGGER refuse_updates BEFORE UPDATE ON audit_event \
         BEGIN SELECT RAISE(ABORT, 'updates refused'); END",
    )
    .execute(&pool)
    .await
    .expect("trigger");

    let sink = Sink::default();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_max_level(tracing::Level::INFO)
        .with_writer({
            let sink = sink.clone();
            move || sink.clone()
        })
        .finish();
    let _logging = tracing::subscriber::set_default(subscriber);
    let response = router(&state)
        .oneshot(
            axum::http::Request::builder()
                .method("POST")
                .uri("/models/engine-demo-tensor/load")
                .body(axum::body::Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), 202, "the action itself succeeded");

    let (id, outcome): (i64, String) =
        sqlx::query_as("SELECT id, outcome FROM audit_event WHERE action = 'load'")
            .fetch_one(&pool)
            .await
            .expect("row");
    assert_eq!(outcome, "pending");
    let text = String::from_utf8(sink.0.lock().expect("sink").clone()).expect("utf8");
    let events: Vec<serde_json::Value> = text
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|record| record["fields"]["event"] == "audit_completion_failed")
        .collect();
    assert_eq!(events.len(), 1, "{text}");
    assert_eq!(events[0]["level"], "ERROR");
    assert_eq!(events[0]["fields"]["audit_id"], id);
    pool.close().await;
    std::fs::remove_dir_all(root).expect("cleanup");
}
