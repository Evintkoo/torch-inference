// Copyright (c) 2026 Torviello.

use std::io::{Read, Write};
use std::net::TcpListener;

use torviello_serve::infrastructure::instance::{claim, running_port, write_record};

#[test]
fn one_holder_at_a_time_and_what_the_last_one_recorded_is_dropped() {
    let folder = tempfile::tempdir().unwrap();
    let record = folder.path().join("serve.json");
    write_record(folder.path(), 8421).unwrap();
    let first = claim(folder.path()).unwrap().expect("free");
    assert!(
        !record.exists(),
        "an old port must not be read while the holder starts"
    );
    write_record(folder.path(), 8422).unwrap();
    assert!(claim(folder.path()).unwrap().is_none());
    assert!(
        record.exists(),
        "who does not get the folder changes nothing in it"
    );
    drop(first);
    // Another test of this program may be starting a process, which holds a
    // copy of the lock until the new program takes over.
    let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while claim(folder.path()).unwrap().is_none() {
        assert!(std::time::Instant::now() < until, "the lock was not freed");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// Answers one request after the other with `body`, as some other program would.
fn stranger(body: impl Fn(u16) -> String + Send + 'static) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut request = [0; 1024];
            let _ = stream.read(&mut request);
            let body = body(port);
            let length = body.len();
            let answer = format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}"
            );
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    port
}

#[tokio::test]
async fn only_a_serve_that_answers_for_the_recorded_port_counts() {
    let folder = tempfile::tempdir().unwrap();
    let _held = claim(folder.path()).unwrap().expect("free");
    let own = |port| format!(r#"{{"serve_version":"0.1.0","port":{port}}}"#);
    for body in [
        (|_| "hello".to_owned()) as fn(u16) -> String,
        |_| r#"{"status":"ok"}"#.to_owned(),
        |port| format!(r#"{{"serve_version":"0.1.0","port":{}}}"#, port ^ 1),
        |port| format!(r#"{{"port":{port}}}"#),
    ] {
        let port = stranger(body);
        write_record(folder.path(), port).unwrap();
        assert_eq!(running_port(folder.path()).await, None, "{}", body(port));
    }
    let port = stranger(own);
    write_record(folder.path(), port).unwrap();
    assert_eq!(running_port(folder.path()).await, Some(port));
}
