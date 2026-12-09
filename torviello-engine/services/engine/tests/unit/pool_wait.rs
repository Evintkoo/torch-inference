// Copyright (c) 2026 Torviello.
//! T-Q-*: the bounded wait before a shed (ticket 0065, H1 to H4, F13).
//! Real pool, real timers and real tasks; nothing is simulated.
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use torviello_engine::AppError;
use torviello_engine::runtime::pool::InferencePool;

/// Slack allowed on a timed wait (`T_WAIT_SLACK`).
const T_WAIT_SLACK: Duration = Duration::from_millis(50);

#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<String>>>);

impl std::io::Write for Lines {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let mut lines = self.0.lock().expect("lines");
        for line in String::from_utf8_lossy(buf).lines() {
            lines.push(line.to_owned());
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Lines {
    type Writer = Self;
    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

fn captured() -> &'static Lines {
    static LINES: std::sync::OnceLock<Lines> = std::sync::OnceLock::new();
    LINES.get_or_init(|| {
        let lines = Lines::default();
        tracing::subscriber::set_global_default(
            tracing_subscriber::fmt()
                .json()
                .with_max_level(tracing::Level::DEBUG)
                .with_writer(lines.clone())
                .finish(),
        )
        .expect("one global subscriber per test binary");
        lines
    })
}

fn pool(wait_ms: u64, waiters: usize) -> Arc<InferencePool> {
    Arc::new(InferencePool::with_wait(1, Duration::from_millis(wait_ms), waiters).expect("pool"))
}

fn is_shed<T>(result: &Result<T, AppError>) -> bool {
    matches!(result, Err(AppError::TooManyRequests { .. }))
}

#[tokio::test]
async fn t_q_0_without_a_wait_a_busy_pool_sheds_at_once() {
    let pool = pool(0, 4);
    let _held = pool.admit("test").expect("permit");
    let started = Instant::now();
    assert!(is_shed(&pool.admit_wait("test").await));
    assert!(
        started.elapsed() < T_WAIT_SLACK,
        "a zero wait must not wait"
    );
}

#[tokio::test]
async fn t_q_2_a_waiter_gets_the_permit_when_it_frees() {
    let pool = pool(500, 4);
    let held = pool.admit("test").expect("permit");
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(50)).await;
        drop(held);
    });
    assert!(
        pool.admit_wait("test").await.is_ok(),
        "freed within the wait"
    );
}

#[tokio::test]
async fn t_q_3_a_waiter_sheds_when_the_wait_expires_and_permits_are_unchanged() {
    let pool = pool(50, 4);
    let held = pool.admit("test").expect("permit");
    let started = Instant::now();
    let result = pool.admit_wait("test").await;
    let waited = started.elapsed();
    assert!(is_shed(&result), "no permit freed in time");
    assert!(
        waited >= Duration::from_millis(50) && waited <= Duration::from_millis(50) + T_WAIT_SLACK,
        "waited {waited:?}, wanted 50 ms within {T_WAIT_SLACK:?}"
    );
    assert_eq!(pool.in_flight(), 1, "the expired wait took nothing");
    drop(held);
    assert_eq!(pool.in_flight(), 0);
}

#[tokio::test]
async fn t_q_bound_1_waiters_beyond_the_line_shed_at_once() {
    let pool = pool(400, 2);
    let _held = pool.admit("test").expect("permit");
    let finished = Arc::new(Mutex::new(0_usize));
    let tasks: Vec<_> = (0..5)
        .map(|_| {
            let (pool, finished) = (Arc::clone(&pool), Arc::clone(&finished));
            tokio::spawn(async move {
                let result = pool.admit_wait("test").await;
                *finished.lock().expect("count") += 1;
                result.is_err()
            })
        })
        .collect();
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(
        *finished.lock().expect("count"),
        3,
        "3 of 5 callers must shed at once; 2 wait"
    );
    for task in tasks {
        assert!(
            task.await.expect("task"),
            "the pool stays held, so all end shed"
        );
    }
}

#[tokio::test]
async fn t_q_cancel_1_dropping_a_waiter_frees_its_place() {
    let pool = pool(5_000, 1);
    let held = pool.admit("test").expect("permit");
    let first = {
        let pool = Arc::clone(&pool);
        tokio::spawn(async move { pool.admit_wait("test").await.is_ok() })
    };
    tokio::time::sleep(Duration::from_millis(50)).await;
    first.abort();
    let _ = first.await;
    let second = {
        let pool = Arc::clone(&pool);
        tokio::spawn(async move { pool.admit_wait("test").await.is_ok() })
    };
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(
        !second.is_finished(),
        "the freed place lets it wait, not shed"
    );
    drop(held);
    assert!(second.await.expect("task"), "it gets the permit");
}

#[tokio::test]
async fn t_q_log_1_an_expired_wait_emits_one_info_event_with_its_route() {
    let lines = captured();
    let pool = pool(20, 4);
    let _held = pool.admit("test").expect("permit");
    for _ in 0..3 {
        let _ = pool.admit_wait("wait-route").await;
    }
    let events: Vec<serde_json::Value> = lines
        .0
        .lock()
        .expect("lines")
        .iter()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|record| record["fields"]["event"] == "inference_wait_expired")
        .filter(|record| record["fields"]["route"] == "wait-route")
        .collect();
    assert_eq!(events.len(), 1, "rate limited to one a second: {events:?}");
    assert_eq!(events[0]["level"], "INFO");
    assert_eq!(events[0]["fields"]["route"], "wait-route");
    assert!(events[0]["fields"]["waited_ms"].as_u64().is_some());
}
