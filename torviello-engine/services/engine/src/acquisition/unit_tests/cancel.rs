// Copyright (c) 2026 Torviello.
//! T-ACQ-1: cancelling a download over real files, sockets and the router.
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use super::*;
use crate::acquisition::{DownloadRequest, Source};
use crate::admin::test_support::{Engine, config_in, send};
use crate::api::{build_state, router};
use crate::auth::LocalKey;
use crate::runtime::test_support::LINEAR_BODY;

fn local(path: &str) -> DownloadRequest {
    DownloadRequest {
        source: SourceRequest::Local {
            path: path.to_owned(),
        },
        expected_digest: None,
    }
}

fn staged_parts(store: &AssetStore) -> usize {
    std::fs::read_dir(store.root().join(crate::asset::STAGING_DIR))
        .expect("staging")
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "part"))
        .count()
}

/// A server that sends the headers and 100 of 1000 bytes, then holds the
/// connection open until the returned flag is set.
fn stalling_server() -> (String, Arc<AtomicBool>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address");
    let done = Arc::new(AtomicBool::new(false));
    let release = Arc::clone(&done);
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut buffer = [0_u8; 4096];
        let _ = stream.read(&mut buffer);
        let head = "HTTP/1.1 200 OK\r\ncontent-length: 1000\r\nconnection: close\r\n\r\n";
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.write_all(&[b'x'; 100]);
        while !release.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(10));
        }
    });
    (format!("http://{address}/model.bin"), done)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_cancelled_download_leaves_no_staging_file_and_can_start_again() {
    let fixture = Fixture::new_with(b"model bytes", 1024, 4, 1);
    let acquisition = &fixture.acquisition;
    let (url, release) = stalling_server();
    {
        let mut jobs = acquisition.jobs.lock().await;
        let source = Source::Https(url);
        let expected = sha256_hex(b"model bytes");
        acquisition
            .launch(&mut jobs, "demo", source, expected)
            .await;
    }
    for _ in 0..500 {
        if acquisition
            .status("demo")
            .await
            .expect("job")
            .bytes_transferred
            > 0
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(
        staged_parts(&acquisition.store),
        1,
        "the download is under way"
    );

    let asked = std::time::Instant::now();
    let cancelled = soon(acquisition.cancel("demo")).await.expect("cancel");
    assert!(
        asked.elapsed() < Duration::from_secs(1),
        "{:?}",
        asked.elapsed()
    );
    release.store(true, Ordering::SeqCst);
    assert_eq!(cancelled.state, DownloadState::Cancelled);
    assert!(cancelled.finished_at.is_some());
    assert_eq!(staged_parts(&acquisition.store), 0);
    assert_eq!(
        acquisition.permits.available_permits(),
        1,
        "its place is free"
    );
    assert_eq!(
        acquisition.status("demo").await.expect("job").state,
        DownloadState::Cancelled
    );
    assert!(matches!(
        soon(acquisition.cancel("demo")).await,
        Err(AppError::NoDownloadRunning)
    ));

    acquisition
        .start("demo", local("model.bin"))
        .await
        .expect("again at once");
    assert_eq!(fixture.wait("demo").await.state, DownloadState::Ready);
}

/// The file is large enough that the cancel meets the copy, the hash and the
/// move into place in different rounds.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_cancel_installs_nothing_or_answers_that_the_model_is_ready() {
    let content = vec![7_u8; 512 * 1024];
    let fixture = Fixture::new(&content, 1 << 20, 4);
    let acquisition = &fixture.acquisition;
    let (mut cancelled, mut late) = (0, 0);
    for round in 0..40_u64 {
        // Round 0 holds the job back and round 1 lets it end, so both answers
        // happen on any machine.
        let gate = match round {
            0 => Some(acquisition.hold_jobs(2).await),
            _ => None,
        };
        acquisition
            .start("demo", local("model.bin"))
            .await
            .expect("start");
        match round {
            0 => {}
            1 => {
                fixture.wait("demo").await;
            }
            _ => tokio::time::sleep(Duration::from_millis(round * 2)).await,
        }
        let answer = soon(acquisition.cancel("demo")).await;
        drop(gate);
        match answer {
            Ok(job) => {
                cancelled += 1;
                assert_eq!(job.state, DownloadState::Cancelled, "round {round}");
                tokio::time::sleep(Duration::from_millis(20)).await;
                assert!(!acquisition.store.is_ready("demo"), "round {round}");
            }
            Err(error) => {
                late += 1;
                assert!(matches!(error, AppError::NoDownloadRunning), "{error:?}");
                assert_eq!(fixture.wait("demo").await.state, DownloadState::Ready);
                assert!(acquisition.store.is_ready("demo"), "round {round}");
            }
        }
        assert_eq!(staged_parts(&acquisition.store), 0, "round {round}");
        let mut jobs = acquisition.claim("demo").await.expect("no job runs");
        acquisition.forget(&mut jobs, "demo").await;
        drop(jobs);
        acquisition.store.remove_model("demo").expect("remove");
    }
    assert!(cancelled > 0 && late > 0, "both: {cancelled} {late}");
}

/// A job that finishes while the cancel waits for its task: a blocking task
/// cannot be aborted, so this order happens every time.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_job_that_becomes_ready_under_a_cancel_answers_none_running() {
    let fixture = Fixture::new_with(b"model bytes", 1024, 4, 0);
    let acquisition = &fixture.acquisition;
    acquisition
        .start("demo", local("model.bin"))
        .await
        .expect("start");
    let job = Arc::clone(&acquisition.jobs.lock().await["demo"]);
    let (started, running) = tokio::sync::oneshot::channel();
    let finishing = tokio::task::spawn_blocking(move || {
        started.send(()).expect("waited for");
        std::thread::sleep(Duration::from_millis(100));
        job.blocking_write().state = DownloadState::Ready;
    });
    // Only a task that has started is beyond an abort.
    running.await.expect("started");
    acquisition.replace_task("demo", finishing);
    assert!(matches!(
        soon(acquisition.cancel("demo")).await,
        Err(AppError::NoDownloadRunning)
    ));
    assert_eq!(acquisition.state("demo").await, Some(DownloadState::Ready));
}

/// A cancel that never returns fails its test instead of hanging it.
async fn soon<T>(answer: impl Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(10), answer)
        .await
        .expect("the cancel returns")
}

async fn delete(engine: &Engine, id: &str) -> (StatusCode, Value) {
    let uri = format!("/models/{id}/download");
    soon(engine.send("DELETE", &uri, None)).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_route_answers_202_404_and_409() {
    let engine = Engine::new("cancel-route");
    std::fs::write(engine.root().join("seed.json"), LINEAR_BODY).expect("seed");
    let (status, body) = delete(&engine, "shipped").await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "model.no_download");
    let (status, body) = delete(&engine, "unknown").await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    // A job that failed is not running and keeps its answer.
    std::fs::write(engine.root().join("bad.json"), b"other bytes").expect("bad");
    engine.download("shipped", "bad.json").await;
    let mut state = Value::Null;
    for _ in 0..500 {
        state = engine.send("GET", "/models/shipped/status", None).await.1;
        if state["data"]["state"] == "failed" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(state["data"]["state"], "failed", "{state}");
    let (status, body) = delete(&engine, "shipped").await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    let (_, body) = engine.send("GET", "/models/shipped/status", None).await;
    assert_eq!(body["data"]["state"], "failed", "{body}");

    let gate = engine.state.acquisition.hold_jobs(2).await;
    engine.download("shipped", "seed.json").await;
    let (status, body) = delete(&engine, "shipped").await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    assert_eq!(body["data"]["state"], "cancelled");
    drop(gate);
    let (_, body) = engine.send("GET", "/models/shipped/status", None).await;
    assert_eq!(body["data"]["state"], "cancelled");
    let (_, body) = engine.send("GET", "/models/shipped", None).await;
    assert_eq!(body["data"]["download_state"], "cancelled");

    let (status, body) = engine.download("shipped", "seed.json").await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    engine.clean();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn cancelling_needs_an_operator_even_on_a_public_path() {
    let secret = "a-test-secret-of-at-least-32-bytes";
    let engine = Engine::new("cancel-role");
    let mut config = config_in(&engine.dir);
    config.auth_enabled = true;
    config
        .access_control
        .public_routes
        .push("/models/{modelId}/download".to_owned());
    let mut state = build_state(config).expect("state");
    state.local_key = LocalKey::from_secret(secret).map(Arc::new);
    let app = router(&state);
    let uri = "/models/shipped/download";
    let (status, body) = send(&app, "DELETE", uri, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    for (role, expected) in [
        ("inference", StatusCode::FORBIDDEN),
        ("operator", StatusCode::CONFLICT),
        ("admin", StatusCode::CONFLICT),
    ] {
        let claims = json!({"sub": "u", "roles": [role], "exp": 4_000_000_000_u64});
        let key = jsonwebtoken::EncodingKey::from_secret(secret.as_bytes());
        let token =
            jsonwebtoken::encode(&jsonwebtoken::Header::default(), &claims, &key).expect("token");
        let request = Request::builder()
            .method("DELETE")
            .uri(uri)
            .header("authorization", format!("Bearer {token}"))
            .body(Body::empty())
            .expect("request");
        let response = app.clone().oneshot(request).await.expect("response");
        assert_eq!(response.status(), expected, "{role}");
        let _ = response.into_body().collect().await;
    }
    engine.clean();
}
