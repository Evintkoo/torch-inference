// Copyright (c) 2026 Torviello.
//! T-PREP-2, T-PREP-4 (stage level), T-LOG-1: the bounded blocking prepare
//! stage (ticket 0065, L8, FR-8.1; F3, F7). Real stage, real blocking threads,
//! real timers and real decodes; nothing is simulated.
#[path = "../support/fixtures_encode.rs"]
mod fixtures_encode;
#[path = "../support/fixtures_flat.rs"]
mod fixtures_flat;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use torviello_engine::AppError;
use torviello_engine::api::classify::decode_image;
use torviello_engine::runtime::prepare::PrepareStage;

/// Slack allowed on a timed wait.
const SLACK: Duration = Duration::from_millis(150);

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

fn stage(slots: usize, wait_ms: u64) -> Arc<PrepareStage> {
    Arc::new(PrepareStage::new(slots, Duration::from_millis(wait_ms)).expect("stage"))
}

fn is_shed<T>(result: &Result<T, AppError>) -> bool {
    matches!(result, Err(AppError::TooManyRequests { .. }))
}

/// A real, slow decode: a flat PNG that is tiny on the wire and long to inflate.
fn slow_png(side: u32) -> axum::body::Bytes {
    fixtures_flat::flat_png(side, side).into()
}

/// Work that holds its slot until `release` is sent, like a long decode.
fn held(release: mpsc::Receiver<()>) -> impl FnOnce() -> Result<(), AppError> + Send + 'static {
    move || {
        let _ = release.recv_timeout(Duration::from_secs(30));
        Ok(())
    }
}

async fn until(what: &str, ready: impl Fn() -> bool) {
    let started = Instant::now();
    while !ready() {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "timed out: {what}"
        );
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
}

/// T-PREP-2 (F3): with 2 slots and 2+k concurrent requests exactly k are shed
/// at once and in-flight never exceeds 2.
#[tokio::test]
async fn t_prep_2_exactly_the_excess_is_shed_and_in_flight_never_exceeds_the_slots() {
    const K: usize = 3;
    let stage = stage(2, 0);
    let (release, gate) = mpsc::channel::<()>();
    let gate = Arc::new(Mutex::new(gate));
    let mut admitted = Vec::new();
    for _ in 0..2 {
        let (stage, gate) = (Arc::clone(&stage), Arc::clone(&gate));
        admitted.push(tokio::spawn(async move {
            stage
                .run("classify", move || {
                    let _ = gate
                        .lock()
                        .expect("gate")
                        .recv_timeout(Duration::from_secs(30));
                    Ok(())
                })
                .await
        }));
    }
    until("both slots taken", || stage.in_flight() == 2).await;
    let mut shed = 0;
    let mut peak = stage.in_flight();
    for _ in 0..K {
        let result = stage.run("classify", || Ok(())).await;
        shed += usize::from(is_shed(&result));
        peak = peak.max(stage.in_flight());
    }
    assert_eq!(shed, K, "exactly k of the 2+k are shed");
    assert!(peak <= 2, "in-flight reached {peak} with 2 slots");
    for _ in 0..2 {
        release.send(()).expect("release");
    }
    for task in admitted {
        assert!(task.await.expect("task").is_ok(), "the admitted 2 finish");
    }
    until("slots free", || stage.in_flight() == 0).await;
}

/// T-PREP-2 with real decodes: while two real slow decodes run, a third caller
/// is shed and the slots are free again afterwards. Each slot keeps decoding
/// until the test has seen both busy: one decode takes about 3 ms, close to
/// the 2 ms poll, so a single decode per slot let the two finish unobserved.
#[tokio::test]
async fn t_prep_2_real_decodes_hold_the_slots() {
    let stage = stage(2, 0);
    let png = slow_png(3_000);
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let decodes = Arc::new(AtomicUsize::new(0));
    let running: Vec<_> = (0..2)
        .map(|_| {
            let (stage, png) = (Arc::clone(&stage), png.clone());
            let (stop, decodes) = (Arc::clone(&stop), Arc::clone(&decodes));
            tokio::spawn(async move {
                stage
                    .run("classify", move || {
                        // At least one decode, even if `stop` is set before
                        // this closure starts: the slot is counted at acquire.
                        loop {
                            decode_image(&png)?;
                            decodes.fetch_add(1, Ordering::SeqCst);
                            if stop.load(Ordering::SeqCst) {
                                return Ok(());
                            }
                        }
                    })
                    .await
            })
        })
        .collect();
    until("both decodes started", || stage.in_flight() == 2).await;
    assert!(is_shed(&stage.run("classify", || Ok(())).await));
    stop.store(true, Ordering::SeqCst);
    for task in running {
        assert!(task.await.expect("task").is_ok());
    }
    assert!(
        decodes.load(Ordering::SeqCst) >= 2,
        "each slot ran a real decode"
    );
    assert_eq!(stage.in_flight(), 0);
}

/// T-PREP-2: a caller that finds every slot busy waits up to the configured
/// time, takes a slot that frees within it, and is shed after it otherwise.
#[tokio::test]
async fn t_prep_2_a_waiter_gets_a_freed_slot_and_sheds_after_the_wait() {
    let stage = stage(1, 400);
    let (release, gate) = mpsc::channel::<()>();
    let first = {
        let stage = Arc::clone(&stage);
        tokio::spawn(async move { stage.run("classify", held(gate)).await })
    };
    until("slot taken", || stage.in_flight() == 1).await;
    let latecomer = {
        let stage = Arc::clone(&stage);
        tokio::spawn(async move { stage.run("classify", || Ok(7_u32)).await })
    };
    tokio::time::sleep(Duration::from_millis(50)).await;
    release.send(()).expect("release");
    assert_eq!(
        latecomer
            .await
            .expect("latecomer")
            .expect("admitted in time"),
        7
    );
    first.await.expect("first").expect("first ok");

    let (release, gate) = mpsc::channel::<()>();
    let holder = {
        let stage = Arc::clone(&stage);
        tokio::spawn(async move { stage.run("classify", held(gate)).await })
    };
    until("slot taken again", || stage.in_flight() == 1).await;
    let started = Instant::now();
    let result = stage.run("classify", || Ok(())).await;
    let waited = started.elapsed();
    assert!(is_shed(&result), "no slot freed within the wait");
    assert!(
        waited >= Duration::from_millis(400) && waited <= Duration::from_millis(400) + SLACK,
        "waited {waited:?}, wanted 400 ms within {SLACK:?}"
    );
    release.send(()).expect("release");
    holder.await.expect("holder").expect("holder ok");
}

/// T-PREP-4 (F7): a request killed mid-prepare keeps its slot until the
/// blocking work ends (the slot lives in the closure), then frees it, and
/// everything the closure owned is dropped.
#[tokio::test]
async fn t_prep_4_a_dropped_request_frees_its_slot_and_what_the_closure_owned() {
    let stage = stage(1, 0);
    let reference = Arc::new(());
    let (release, gate) = mpsc::channel::<()>();
    let task = {
        let (stage, reference) = (Arc::clone(&stage), Arc::clone(&reference));
        tokio::spawn(async move {
            stage
                .run("classify", move || {
                    std::hint::black_box(&reference);
                    let _ = gate.recv_timeout(Duration::from_secs(30));
                    Ok(())
                })
                .await
        })
    };
    until("slot taken", || stage.in_flight() == 1).await;
    task.abort();
    let _ = task.await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(
        stage.in_flight(),
        1,
        "the running closure still owns the slot"
    );
    assert_eq!(Arc::strong_count(&reference), 2, "and the reference");
    release.send(()).expect("release");
    until("slot released", || stage.in_flight() == 0).await;
    until("reference released", || Arc::strong_count(&reference) == 1).await;
    assert!(
        stage.run("classify", || Ok(())).await.is_ok(),
        "the slot is reusable"
    );
}

/// A panicking closure answers `Internal` and still frees its slot.
#[tokio::test]
async fn t_prep_4_a_panicking_closure_frees_its_slot() {
    let stage = stage(1, 0);
    let counter = Arc::new(AtomicUsize::new(0));
    let result = stage
        .run::<(), _>("classify", {
            let counter = Arc::clone(&counter);
            move || {
                counter.fetch_add(1, Ordering::SeqCst);
                panic!("decoder bug");
            }
        })
        .await;
    assert!(matches!(result, Err(AppError::Internal)));
    until("slot released", || stage.in_flight() == 0).await;
}

#[test]
fn a_stage_without_slots_is_refused() {
    assert!(PrepareStage::new(0, Duration::ZERO).is_err());
}

/// T-LOG-1: a shed emits one `prepare_shed` warn event with route and slots,
/// rate limited to one a second.
#[tokio::test]
async fn t_log_1_a_shed_emits_one_warn_event_per_second() {
    let lines = captured();
    let stage = stage(1, 0);
    let (release, gate) = mpsc::channel::<()>();
    let first = {
        let stage = Arc::clone(&stage);
        tokio::spawn(async move { stage.run("log-route", held(gate)).await })
    };
    until("slot taken", || stage.in_flight() == 1).await;
    for _ in 0..4 {
        assert!(is_shed(&stage.run("log-route", || Ok(())).await));
    }
    release.send(()).expect("release");
    first.await.expect("first").expect("first ok");
    let events: Vec<serde_json::Value> = lines
        .0
        .lock()
        .expect("lines")
        .iter()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|record| record["fields"]["event"] == "prepare_shed")
        .filter(|record| record["fields"]["route"] == "log-route")
        .collect();
    assert_eq!(events.len(), 1, "rate limited to one a second: {events:?}");
    assert_eq!(events[0]["level"], "WARN");
    assert_eq!(events[0]["fields"]["route"], "log-route");
    assert_eq!(events[0]["fields"]["slots"], 1);
}
