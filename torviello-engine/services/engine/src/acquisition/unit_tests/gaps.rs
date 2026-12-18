// Copyright (c) 2026 Torviello.
//! Acquisition paths that need a parked job: closed permits, a source that
//! vanishes before the job runs, progress streams that outlive their reader,
//! and the allowlist per source scheme.

use std::time::Duration;

use tokio_stream::StreamExt;

use super::*;
use crate::acquisition::DownloadRequest;

fn local_request() -> DownloadRequest {
    DownloadRequest {
        source: Fixture::local(),
        expected_digest: None,
    }
}

/// A fixture whose job is accepted but parked on a permit that never opens.
async fn parked() -> Fixture {
    let fixture = Fixture::new_with(b"model bytes", 1024, 4, 0);
    let job = fixture
        .acquisition
        .start("demo", local_request())
        .await
        .expect("start");
    assert_eq!(job.state, DownloadState::Queued);
    fixture
}

async fn job_ref(fixture: &Fixture) -> JobRef {
    fixture
        .acquisition
        .jobs
        .lock()
        .await
        .get("demo")
        .cloned()
        .expect("job")
}

async fn next_event(
    stream: &mut (
             impl tokio_stream::Stream<
        Item = Result<axum::response::sse::Event, std::convert::Infallible>,
    > + Unpin
         ),
) -> Option<String> {
    let item = tokio::time::timeout(Duration::from_secs(3), stream.next())
        .await
        .expect("progress event within 3s")?;
    Some(format!("{:?}", item.expect("infallible")))
}

#[tokio::test]
#[should_panic(expected = "download did not finish")]
async fn the_wait_helper_gives_up_on_a_job_that_never_finishes() {
    let fixture = parked().await;
    fixture.wait("demo").await;
}

#[tokio::test]
async fn closed_permits_fail_the_job_as_source_unavailable() {
    let fixture = parked().await;
    fixture.acquisition.permits.close();
    let done = fixture.wait("demo").await;
    assert_eq!(done.state, DownloadState::Failed);
    assert_eq!(done.error_code, Some(AppError::SourceUnavailable.code()));
    assert!(done.finished_at.is_some());
}

#[tokio::test]
async fn a_source_that_vanishes_before_the_job_runs_fails_with_its_own_code() {
    let fixture = parked().await;
    std::fs::remove_file(fixture.root.join("model.bin")).expect("remove source");
    fixture.acquisition.permits.add_permits(1);
    let done = fixture.wait("demo").await;
    assert_eq!(done.state, DownloadState::Failed);
    assert_eq!(done.error_code, Some(AppError::InvalidSource.code()));
    assert!(!fixture.acquisition.store.is_ready("demo"));
}

#[tokio::test]
async fn progress_streams_each_change_once_and_end_at_the_terminal_state() {
    let fixture = parked().await;
    let mut stream = fixture.acquisition.progress("demo").await.expect("stream");
    let first = next_event(&mut stream).await.expect("first");
    assert!(first.contains("queued"), "{first}");
    let unchanged = tokio::time::timeout(Duration::from_millis(450), stream.next()).await;
    assert!(
        unchanged.is_err(),
        "an unchanged job must not repeat its event"
    );

    let job = job_ref(&fixture).await;
    {
        let mut current = job.write().await;
        current.state = DownloadState::Downloading;
        current.bytes_transferred = 5;
    }
    let second = next_event(&mut stream).await.expect("second");
    assert!(
        second.contains("downloading") && second.contains(":5,"),
        "{second}"
    );

    {
        let mut current = job.write().await;
        current.state = DownloadState::Failed;
        current.error_code = Some("model.invalid_source");
    }
    let last = next_event(&mut stream).await.expect("last");
    assert!(last.contains("model.download_failed"), "{last}");
    assert!(next_event(&mut stream).await.is_none(), "stream must end");
}

#[tokio::test]
async fn a_progress_task_stops_when_its_reader_is_gone() {
    let fixture = parked().await;
    let job = job_ref(&fixture).await;
    let baseline = Arc::strong_count(&job);
    let mut stream = fixture.acquisition.progress("demo").await.expect("stream");
    next_event(&mut stream).await.expect("first");
    assert_eq!(Arc::strong_count(&job), baseline + 1, "task holds the job");
    drop(stream);
    job.write().await.bytes_transferred = 9;
    for _ in 0..100 {
        if Arc::strong_count(&job) == baseline {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("progress task kept running with no reader");
}

fn acquisition_allowing(hosts: &[&str]) -> (Acquisition, std::path::PathBuf) {
    let root = std::env::temp_dir().join(format!("torviello-acq-{}", uuid::Uuid::new_v4()));
    let mut cfg = config(root.to_str().expect("utf8"), 1024);
    cfg.model_source_allowlist = hosts.iter().map(|host| (*host).to_owned()).collect();
    let store = Arc::new(AssetStore::new(&root, 1024).expect("store"));
    let acquisition =
        Acquisition::new(&cfg, store, Arc::new(ModelRegistry::default())).expect("acq");
    (acquisition, root)
}

#[test]
fn https_and_huggingface_sources_are_accepted_only_for_allowlisted_hosts() {
    let https = SourceRequest::Https {
        url: "https://models.example/model.bin".to_owned(),
    };
    let hugging_face = SourceRequest::Huggingface {
        repository: "org/model".to_owned(),
        revision: "main".to_owned(),
        file: "model.pt".to_owned(),
    };
    let (open, open_root) = acquisition_allowing(&["models.example", "huggingface.co"]);
    assert!(open.validate_source(&https).is_ok());
    assert!(open.validate_source(&hugging_face).is_ok());
    let (closed, closed_root) = acquisition_allowing(&["models.example"]);
    assert!(closed.validate_source(&https).is_ok());
    assert_eq!(
        closed
            .validate_source(&hugging_face)
            .err()
            .map(|e| e.code()),
        Some(AppError::InvalidSource.code())
    );
    for root in [open_root, closed_root] {
        let _ = std::fs::remove_dir_all(root);
    }
}

/// Loopback server that answers every request with a 302 to the next path.
/// Returns the base URL and a counter of requests served.
fn redirecting_server() -> (String, Arc<std::sync::atomic::AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let base = format!("http://{}", listener.local_addr().expect("addr"));
    let hits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = Arc::clone(&hits);
    let location_base = base.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut buffer = [0_u8; 2048];
            let _ = stream.read(&mut buffer);
            let served = counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            let response = format!(
                "HTTP/1.1 302 Found\r\nlocation: {location_base}/{served}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
            );
            let _ = stream.write_all(response.as_bytes());
        }
    });
    (base, hits)
}

fn client(require_https: bool) -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(crate::acquisition::redirect_policy(
            vec!["127.0.0.1".to_owned()],
            require_https,
        ))
        .build()
        .expect("client")
}

#[tokio::test]
async fn a_redirect_chain_is_cut_off_after_the_fourth_request() {
    let (base, hits) = redirecting_server();
    let response = client(false)
        .get(format!("{base}/start"))
        .send()
        .await
        .expect("response");
    assert_eq!(
        response.status(),
        302,
        "the last redirect is returned, not followed"
    );
    assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 4);
}

#[tokio::test]
async fn a_plain_http_redirect_target_is_refused_when_https_is_required() {
    let (base, hits) = redirecting_server();
    let strict = client(true)
        .get(format!("{base}/start"))
        .send()
        .await
        .expect("response");
    assert_eq!(strict.status(), 302);
    assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 1);
}
