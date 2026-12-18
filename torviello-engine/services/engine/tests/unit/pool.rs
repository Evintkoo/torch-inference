// Copyright (c) 2026 Torviello.
//! T-POOL-*: the bounded inference pool (AC-ENG-28, ENG-022, PERF-02.01/.05).
//! Closures block on real channels and real threads; nothing is simulated.
#[path = "../support/engine_config.rs"]
mod engine_config;
#[path = "../support/ref_model.rs"]
mod ref_model;

use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use torviello_engine::AppError;
use torviello_engine::runtime::pool::InferencePool;

/// Every tracing event of the process, one JSON object per line.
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

fn events(name: &str) -> Vec<serde_json::Value> {
    captured()
        .0
        .lock()
        .expect("lines")
        .iter()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|record| record["fields"]["event"] == name)
        .collect()
}

fn runtime(workers: usize) -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(workers)
        .enable_all()
        .build()
        .expect("runtime")
}

async fn until(what: &str, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(1);
    while !condition() {
        assert!(
            Instant::now() < deadline,
            "{what} did not happen within 1 s"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

#[test]
fn t_pool_0_zero_permits_is_refused() {
    assert!(matches!(InferencePool::new(0), Err(AppError::InvalidInput)));
    assert_eq!(InferencePool::new(3).expect("pool").limit(), 3);
}

#[test]
fn t_pool_1_the_work_runs_off_the_reactor_threads() {
    runtime(1).block_on(async {
        let worker = tokio::spawn(async { std::thread::current().id() })
            .await
            .expect("worker id");
        let pool = InferencePool::new(2).expect("pool");
        let ran_on = pool
            .run("test", || Ok(std::thread::current().id()))
            .await
            .expect("run");
        assert_ne!(ran_on, worker, "inference ran on the only reactor thread");
    });
}

#[test]
fn t_pool_2_n_plus_k_concurrent_requests_shed_exactly_k() {
    runtime(2).block_on(async {
        let pool = Arc::new(InferencePool::new(2).expect("pool"));
        let (release, gate) = mpsc::channel::<()>();
        let gate = Arc::new(Mutex::new(gate));
        let mut tasks = tokio::task::JoinSet::new();
        for _ in 0..5 {
            let (pool, gate) = (Arc::clone(&pool), Arc::clone(&gate));
            tasks.spawn(async move {
                pool.run("classify", move || {
                    let _ = gate
                        .lock()
                        .expect("gate")
                        .recv_timeout(Duration::from_secs(5));
                    Ok(())
                })
                .await
            });
        }
        // Admission is immediate, so the three that did not get a permit
        // return before any closure is released.
        let mut shed = 0;
        for _ in 0..3 {
            let outcome = tokio::time::timeout(Duration::from_secs(1), tasks.join_next())
                .await
                .expect("an over-limit request was queued instead of shed")
                .expect("task")
                .expect("join");
            assert!(
                matches!(
                    outcome,
                    Err(AppError::TooManyRequests {
                        retry_after_seconds: 1
                    })
                ),
                "an over-limit request must be shed with 429, got {outcome:?}"
            );
            shed += 1;
        }
        assert_eq!(shed, 3);
        assert_eq!(
            pool.in_flight(),
            2,
            "no request may be queued past the limit"
        );
        release.send(()).expect("release");
        release.send(()).expect("release");
        while let Some(outcome) = tasks.join_next().await {
            assert!(outcome.expect("join").is_ok());
        }
        assert_eq!(pool.in_flight(), 0);
    });
}

#[test]
fn t_pool_3_the_model_guard_lives_until_the_closure_ends() {
    runtime(2).block_on(async {
        let state = ref_model::state_with_model(engine_config::config()).await;
        let pool = InferencePool::new(1).expect("pool");
        let guard = state.models.acquire(ref_model::MODEL_ID).expect("guard");
        assert_eq!(
            state
                .models
                .slot_state(ref_model::MODEL_ID)
                .expect("slot")
                .references,
            1
        );
        let (release, gate) = mpsc::channel::<()>();
        let (started_tx, started) = mpsc::channel::<()>();
        let running = tokio::spawn({
            let pool = Arc::new(pool);
            async move {
                pool.run("classify", move || {
                    started_tx.send(()).expect("started");
                    gate.recv_timeout(Duration::from_secs(5)).expect("release");
                    drop(guard);
                    Ok(())
                })
                .await
            }
        });
        started
            .recv_timeout(Duration::from_secs(1))
            .expect("closure started");
        assert_eq!(
            state
                .models
                .slot_state(ref_model::MODEL_ID)
                .expect("slot")
                .references,
            1,
            "the guard must still be held while the closure runs"
        );
        release.send(()).expect("release");
        running.await.expect("join").expect("run");
        assert_eq!(
            state
                .models
                .slot_state(ref_model::MODEL_ID)
                .expect("slot")
                .references,
            0
        );
    });
}

#[test]
fn t_pool_4_a_dropped_request_frees_the_permit_and_the_guard() {
    runtime(2).block_on(async {
        let state = ref_model::state_with_model(engine_config::config()).await;
        let pool = Arc::new(InferencePool::new(1).expect("pool"));
        let guard = state.models.acquire(ref_model::MODEL_ID).expect("guard");
        let (release, gate) = mpsc::channel::<()>();
        let (started_tx, started) = mpsc::channel::<()>();
        let request = tokio::spawn({
            let pool = Arc::clone(&pool);
            async move {
                pool.run("classify", move || {
                    started_tx.send(()).expect("started");
                    gate.recv_timeout(Duration::from_secs(5)).expect("release");
                    drop(guard);
                    Ok(())
                })
                .await
            }
        });
        started
            .recv_timeout(Duration::from_secs(1))
            .expect("closure started");
        // The client disconnects: the request future is dropped mid-inference.
        request.abort();
        let _ = request.await;
        // The running closure cannot be aborted, so the bound stays honest:
        assert_eq!(
            pool.in_flight(),
            1,
            "the thread is still busy, the permit stays"
        );
        assert!(matches!(
            pool.run("classify", || Ok(())).await,
            Err(AppError::TooManyRequests { .. })
        ));
        release.send(()).expect("release");
        until("permit release", || pool.in_flight() == 0).await;
        until("model reference release", || {
            state
                .models
                .slot_state(ref_model::MODEL_ID)
                .is_ok_and(|slot| slot.references == 0)
        })
        .await;
    });
}

#[test]
fn t_pool_5_a_panicking_closure_is_an_internal_error_and_releases_everything() {
    runtime(2).block_on(async {
        let state = ref_model::state_with_model(engine_config::config()).await;
        let pool = InferencePool::new(1).expect("pool");
        let guard = state.models.acquire(ref_model::MODEL_ID).expect("guard");
        let outcome = pool
            .run("classify", move || -> Result<(), AppError> {
                let _held = guard;
                panic!("inference crashed");
            })
            .await;
        assert!(matches!(outcome, Err(AppError::Internal)));
        until("permit release", || pool.in_flight() == 0).await;
        assert_eq!(
            state
                .models
                .slot_state(ref_model::MODEL_ID)
                .expect("slot")
                .references,
            0
        );
        assert!(pool.run("classify", || Ok(())).await.is_ok());
    });
}

#[test]
fn t_pool_6_events_are_complete_rate_limited_and_free_of_payloads() {
    let _ = captured();
    runtime(2).block_on(async {
        let pool = Arc::new(InferencePool::new(1).expect("pool"));
        let (release, gate) = mpsc::channel::<()>();
        let (started_tx, started) = mpsc::channel::<()>();
        let holder = tokio::spawn({
            let pool = Arc::clone(&pool);
            async move {
                pool.run("event-route", move || {
                    started_tx.send(()).expect("started");
                    gate.recv_timeout(Duration::from_secs(5)).expect("release");
                    Ok(())
                })
                .await
            }
        });
        started
            .recv_timeout(Duration::from_secs(1))
            .expect("started");
        for _ in 0..4 {
            assert!(pool.run("event-route", || Ok(())).await.is_err());
        }
        release.send(()).expect("release");
        holder.await.expect("join").expect("run");
    });
    let shed: Vec<_> = events("inference_shed")
        .into_iter()
        .filter(|record| record["fields"]["route"] == "event-route")
        .collect();
    assert_eq!(
        shed.len(),
        1,
        "four sheds inside one second log once: {shed:?}"
    );
    assert_eq!(shed[0]["level"], "WARN");
    assert_eq!(shed[0]["fields"]["limit"], 1);
    assert_eq!(shed[0]["fields"]["queue_depth"], 1);
    let timing: Vec<_> = events("inference_timing")
        .into_iter()
        .filter(|record| record["fields"]["route"] == "event-route")
        .collect();
    assert_eq!(timing.len(), 1);
    assert_eq!(timing[0]["level"], "DEBUG");
    assert!(timing[0]["fields"]["wait_us"].is_u64() && timing[0]["fields"]["run_us"].is_u64());
    // Other tests in this binary build engine state (and so log the pool
    // configuration) concurrently: pick this call out by its intra_threads.
    InferencePool::log_config(3, 7, 512);
    let config: Vec<_> = events("pool_config")
        .into_iter()
        .filter(|record| record["fields"]["intra_threads"] == 7)
        .collect();
    assert_eq!(config.len(), 1);
    assert_eq!(config[0]["level"], "INFO");
    assert_eq!(config[0]["fields"]["permits"], 3);
    assert_eq!(config[0]["fields"]["blocking_max"], 512);
    for record in shed.iter().chain(&timing).chain(&config) {
        assert!(
            record.to_string().len() <= 1024,
            "log record over the 1 KiB cap"
        );
        let keys: Vec<_> = record["fields"]
            .as_object()
            .expect("fields")
            .keys()
            .cloned()
            .collect();
        assert!(
            keys.iter().all(|key| matches!(
                key.as_str(),
                "message"
                    | "event"
                    | "route"
                    | "queue_depth"
                    | "limit"
                    | "wait_us"
                    | "run_us"
                    | "permits"
                    | "intra_threads"
                    | "blocking_max"
            )),
            "unexpected field in {keys:?}"
        );
    }
}

#[test]
fn t_pool_7_sheds_are_counted_in_a_bounded_metric() {
    runtime(1).block_on(async {
        let pool = InferencePool::new(1).expect("pool");
        let held = pool.admit("metric-route").expect("first admit");
        assert!(pool.admit("metric-route").is_err());
        drop(held);
    });
    let metrics = torviello_engine::observability::metrics_endpoint();
    assert!(
        metrics.contains("inference_shed_total{route=\"metric-route\"} 1"),
        "{metrics}"
    );
}

/// T-POOL-8: `inference_intra_threads` reaches libtorch. 0 leaves libtorch's
/// own count untouched; a positive value set at startup (`build_state`) is the
/// count a fresh inference thread sees. One test, because the setting is
/// process-wide.
#[cfg(feature = "torchscript")]
#[test]
fn t_pool_8_intra_threads_reach_libtorch_on_inference_threads() {
    let on_fresh_thread = || {
        std::thread::spawn(tch::get_num_threads)
            .join()
            .expect("thread")
    };
    let default = on_fresh_thread();
    assert!(default >= 1);
    torviello_engine::runtime::pool::apply_intra_threads(0);
    assert_eq!(on_fresh_thread(), default, "0 must keep libtorch's default");

    let wanted = if default == 3 { 2 } else { 3 };
    torviello_engine::runtime::pool::apply_intra_threads(wanted);
    assert_eq!(on_fresh_thread(), i32::try_from(wanted).expect("small"));

    let mut config = engine_config::config();
    config.inference_intra_threads = 2;
    let _state = torviello_engine::api::build_state(config).expect("state");
    assert_eq!(on_fresh_thread(), 2);
    let blocking = runtime(1).block_on(async {
        tokio::task::spawn_blocking(tch::get_num_threads)
            .await
            .expect("blocking")
    });
    assert_eq!(blocking, 2);
}

/// T-OPT-ADAPT-1: the thread count a request gets is the budget divided by the
/// requests in flight, at least one, and zero only when adaptation is off.
#[test]
fn adaptive_threads_divide_the_budget_by_the_requests_in_flight() {
    use torviello_engine::runtime::pool::adaptive_threads;
    assert_eq!(adaptive_threads(2, 1), 2);
    assert_eq!(adaptive_threads(2, 2), 1);
    assert_eq!(adaptive_threads(2, 3), 1, "never below one thread");
    assert_eq!(adaptive_threads(4, 2), 2);
    assert_eq!(adaptive_threads(4, 3), 1);
    assert_eq!(adaptive_threads(1, 1), 1);
    assert_eq!(
        adaptive_threads(0, 1),
        0,
        "a zero budget means adaptation is off"
    );
}

/// T-OPT-ADAPT-2: a real pool hands each admission the share that matches how
/// many requests hold a permit at that moment; without a budget it hands none.
#[tokio::test]
async fn admissions_carry_the_thread_share_for_the_load_they_found() {
    let pool = InferencePool::new(2)
        .expect("pool")
        .with_adaptive_threads(2);
    let first = pool.admit("t").expect("first");
    assert_eq!(first.threads(), Some(2), "alone: the whole budget");
    let second = pool.admit("t").expect("second");
    assert_eq!(second.threads(), Some(1), "two in flight: one thread each");
    drop(first);
    drop(second);
    let again = pool.admit("t").expect("again");
    assert_eq!(again.threads(), Some(2), "alone again: the whole budget");

    let plain = InferencePool::new(2).expect("pool");
    assert_eq!(plain.admit("t").expect("plain").threads(), None);
}
