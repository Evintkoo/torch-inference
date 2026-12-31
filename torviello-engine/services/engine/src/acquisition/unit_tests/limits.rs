// Copyright (c) 2026 Torviello.
//! A slow source is waited for as long as it sends; a silent one is not.

use std::time::{Duration, Instant};

use super::*;
use crate::acquisition::transfer::Limits;

/// Sends `parts` bytes of a body of `length`, one every `pause`, then stays.
fn slow(length: usize, parts: usize, pause: Duration) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address");
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let _ = stream.read(&mut [0_u8; 4096]);
        let head = format!("HTTP/1.1 200 OK\r\ncontent-length: {length}\r\n\r\n");
        if length > 0 {
            let _ = stream.write_all(head.as_bytes());
        }
        for _ in 0..parts {
            std::thread::sleep(pause);
            let _ = stream.write_all(b"x");
        }
        std::thread::sleep(Duration::from_secs(3));
    });
    format!("http://{address}/model.bin")
}

async fn fetch(url: &str, total_ms: u64, idle_ms: u64) -> Result<usize, AppError> {
    let root = std::env::temp_dir().join(format!("torviello-slow-{}", uuid::Uuid::new_v4()));
    let store = AssetStore::new(&root, 1024).expect("store");
    let limits = Limits {
        total: Duration::from_millis(total_ms),
        idle: Some(Duration::from_millis(idle_ms)),
    };
    let client = reqwest::Client::new();
    let staged =
        download_to_staging(&client, &store, url, "t", &super::download::job(), limits).await;
    let length = staged.map(|path| std::fs::read(path).expect("bytes").len());
    let _ = std::fs::remove_dir_all(root);
    length
}

#[tokio::test]
async fn a_source_that_keeps_sending_is_waited_for_past_the_idle_limit() {
    // Twelve pauses of 100 ms: longer than the idle limit three times over.
    let url = slow(12, 12, Duration::from_millis(100));
    assert_eq!(fetch(&url, 10_000, 400).await.expect("whole"), 12);
}

#[tokio::test]
async fn a_source_that_goes_silent_is_given_up() {
    let pause = Duration::from_millis(10);
    // Before its first line, and in the middle of the file.
    for url in [slow(0, 0, pause), slow(12, 3, pause)] {
        let begun = Instant::now();
        let ended = fetch(&url, 10_000, 200).await;
        assert!(matches!(ended, Err(AppError::SourceTimeout)), "{ended:?}");
        assert!(begun.elapsed() < Duration::from_millis(1500));
    }
}

#[tokio::test]
async fn a_download_past_the_whole_limit_says_it_ran_out_of_time() {
    // Still sending when the time is up, and never a first line.
    let pause = Duration::from_millis(100);
    for url in [slow(12, 12, pause), slow(0, 0, pause)] {
        let ended = fetch(&url, 400, 10_000).await;
        assert!(matches!(ended, Err(AppError::Timeout)), "{ended:?}");
    }
}

/// A server that does not even take the connection is not a download that ran
/// out of time.
#[tokio::test]
async fn a_server_that_cannot_be_connected_to_is_unreachable() {
    let root = std::env::temp_dir().join(format!("torviello-unreachable-{}", uuid::Uuid::new_v4()));
    let store = AssetStore::new(&root, 1024).expect("store");
    // No route leads there: the connection is never answered.
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_millis(200))
        .build()
        .expect("client");
    let limits = Limits {
        total: Duration::from_secs(10),
        idle: None,
    };
    let url = "http://10.255.255.1/model.bin";
    let ended =
        download_to_staging(&client, &store, url, "t", &super::download::job(), limits).await;
    assert!(
        matches!(ended, Err(AppError::SourceUnreachable)),
        "{ended:?}"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn an_address_that_is_none_says_the_source_is_unavailable() {
    let ended = fetch("http://", 1000, 1000).await;
    assert!(
        matches!(ended, Err(AppError::SourceUnavailable)),
        "{ended:?}"
    );
}
