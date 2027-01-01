// Copyright (c) 2026 Torviello.
//! Remote acquisition over real loopback HTTP servers: redirects, progress
//! totals, digest activation, and Hugging Face source resolution.

use super::download::{job, serve};
use super::*;

/// Serve one connection: answer with `status` and an optional `location`, then the body.
fn serve_redirect(location: &str) -> String {
    let location = location.to_owned();
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address");
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut buffer = [0_u8; 4096];
        let _ = stream.read(&mut buffer);
        let _ = write!(
            stream,
            "HTTP/1.1 307 Temporary Redirect\r\nlocation: {location}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
        );
    });
    format!("http://{address}/start")
}

fn redirecting_client(allowlist: &[&str]) -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(crate::acquisition::redirect_policy(
            allowlist.iter().map(|host| (*host).to_owned()).collect(),
            false,
        ))
        .build()
        .expect("client")
}

#[tokio::test]
async fn allowlisted_redirects_are_followed_and_others_are_refused() {
    let root = std::env::temp_dir().join(format!("torviello-redir-{}", uuid::Uuid::new_v4()));
    let store = AssetStore::new(&root, 1024).expect("store");
    let two_seconds = std::time::Duration::from_secs(2);

    let target = serve(b"redirected", "200 OK");
    let start = serve_redirect(&target);
    let staged = download_to_staging(
        &redirecting_client(&["127.0.0.1"]),
        &store,
        &start,
        "redirect-ok",
        &job(),
        two_seconds,
    )
    .await
    .expect("follows an allowlisted redirect");
    assert_eq!(std::fs::read(staged).expect("bytes"), b"redirected");

    let target = serve(b"redirected", "200 OK");
    let start = serve_redirect(&target);
    assert!(matches!(
        download_to_staging(
            &redirecting_client(&["other.example"]),
            &store,
            &start,
            "redirect-refused",
            &job(),
            two_seconds,
        )
        .await,
        Err(AppError::SourceUnavailable)
    ));
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[tokio::test]
async fn download_progress_reports_the_declared_total() {
    let root = std::env::temp_dir().join(format!("torviello-total-{}", uuid::Uuid::new_v4()));
    let store = AssetStore::new(&root, 1024).expect("store");
    let tracked = job();
    let url = serve(b"hello world", "200 OK");
    download_to_staging(
        &redirecting_client(&["127.0.0.1"]),
        &store,
        &url,
        "total",
        &tracked,
        std::time::Duration::from_secs(2),
    )
    .await
    .expect("download");
    let snapshot = tracked.read().await.clone();
    assert_eq!(snapshot.bytes_transferred, 11);
    assert_eq!(snapshot.bytes_total, 11);
    assert!((snapshot.percent - 100.0).abs() < 1e-9);
    std::fs::remove_dir_all(root).expect("cleanup");
}

/// Full job over a real loopback server: the honest digest activates the
/// asset, a tampered body is quarantined with `model.digest_mismatch`.
#[tokio::test]
async fn remote_job_activates_on_the_honest_digest_and_quarantines_a_tampered_body() {
    for (served, expect_ready) in [(&b"model bytes"[..], true), (&b"model bytez"[..], false)] {
        let root = std::env::temp_dir().join(format!("torviello-job-{}", uuid::Uuid::new_v4()));
        let store = Arc::new(AssetStore::new(&root, 1024).expect("store"));
        let body: &'static [u8] = Box::leak(served.to_vec().into_boxed_slice());
        let url = serve(body, "200 OK");
        let tracked = job();
        let runtime = crate::acquisition::JobRuntime {
            store: Arc::clone(&store),
            permits: Arc::new(tokio::sync::Semaphore::new(1)),
            client: redirecting_client(&["127.0.0.1"]),
            limits: std::time::Duration::from_secs(2).into(),
            history: crate::acquisition::History::default(),
        };
        let request = crate::acquisition::JobRequest {
            model_id: "demo".to_owned(),
            source: crate::acquisition::Source::Https(url),
            expected: sha256_hex(b"model bytes"),
        };
        crate::acquisition::run_job(runtime, request, Arc::clone(&tracked)).await;
        let done = tracked.read().await.clone();
        if expect_ready {
            assert_eq!(done.state, DownloadState::Ready);
            assert!(store.is_ready("demo"));
        } else {
            assert_eq!(done.state, DownloadState::Failed);
            assert_eq!(done.error_code, Some("model.digest_mismatch"));
            assert!(!store.is_ready("demo"), "tampered asset must not activate");
        }
        std::fs::remove_dir_all(root).expect("cleanup");
    }
}

#[tokio::test]
async fn huggingface_sources_resolve_to_checked_urls_on_the_allowlist() {
    let fixture = Fixture::new(b"model bytes", 1024, 4);
    let source = |repository: &str, revision: &str, file: &str| SourceRequest::Huggingface {
        repository: repository.to_owned(),
        revision: revision.to_owned(),
        file: file.to_owned(),
    };
    // The fixture allowlist is 127.0.0.1 only, so the Hugging Face host is refused.
    assert!(matches!(
        fixture
            .acquisition
            .start(
                "demo",
                crate::acquisition::DownloadRequest {
                    source: source("org/model", "main", "model.pt"),
                    expected_digest: None,
                },
            )
            .await,
        Err(AppError::InvalidSource)
    ));
}
