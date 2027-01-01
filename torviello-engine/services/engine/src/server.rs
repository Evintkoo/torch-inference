// Copyright (c) 2026 Torviello.
//! Process server lifecycle for ENG-003 and ENG-021.
use std::future::IntoFuture;
use std::time::Duration;

use tokio::net::TcpListener;

use crate::api::{build_state, router};
use crate::config::Config;
use crate::observability::record_startup;

pub async fn run(
    config: Config,
    shutdown: impl std::future::Future<Output = ()> + Send + 'static,
) -> Result<(), Box<dyn std::error::Error>> {
    let bind_address = config.bind_address();
    #[cfg(feature = "telemetry")]
    crate::telemetry::init_from_env()?;
    let state = build_state(config.clone())?;
    #[cfg(feature = "persistence")]
    let mut state = state;
    #[cfg(feature = "persistence")]
    let maintenance = {
        let audit = crate::persistence::AuditStore::new(
            config.database_url.clone(),
            config.retention_max_age_days,
        )
        .with_max_bytes(config.max_size_bytes);
        audit.initialize().await?;
        state
            .acquisition
            .attach_history(crate::acquisition::History::durable(audit.clone()));
        state.audit = Some(audit.clone());
        spawn_purge(
            audit,
            Duration::from_secs(crate::persistence::PURGE_INTERVAL_SECS),
        )
    };
    record_startup(env!("CARGO_PKG_VERSION"));
    crate::asset::announce_digest();

    let listener = TcpListener::bind(bind_address).await?;
    // With port 0 the system chooses, and only this line says which.
    let address = listener.local_addr()?;
    tracing::info!(event = "listening", %address, port = address.port(), "listening");

    let (shutdown_tx, mut shutdown_rx) = tokio::sync::watch::channel(());
    let server = axum::serve(listener, router(&state))
        .with_graceful_shutdown(async move {
            shutdown.await;
            let _ = shutdown_tx.send(());
        })
        .into_future();
    tokio::pin!(server);
    tokio::select! {
        result = &mut server => result?,
        _ = shutdown_rx.changed() => {
            if let Ok(result) = tokio::time::timeout(
                Duration::from_millis(config.shutdown_timeout_ms),
                &mut server,
            ).await {
                result?;
            } else {
                tracing::warn!("graceful shutdown timed out");
            }
        }
    }
    #[cfg(feature = "persistence")]
    maintenance.abort();
    #[cfg(feature = "telemetry")]
    if let Some(telemetry) = crate::telemetry::global() {
        telemetry.shutdown();
    }
    Ok(())
}

/// Purge expired audit rows every `period`, first after one period. A failed
/// purge is logged and retried next period; it never stops the engine.
#[cfg(feature = "persistence")]
fn spawn_purge(
    audit: crate::persistence::AuditStore,
    period: Duration,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(period);
        interval.tick().await;
        loop {
            interval.tick().await;
            if let Err(error) = audit.purge().await {
                tracing::warn!(%error, event = "audit_retention_failed", "audit retention purge failed");
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Accelerators, AccessControl, AuthMode};

    fn config(port: u16, database_url: String) -> Config {
        Config {
            host: "127.0.0.1".to_owned(),
            port,
            auth_enabled: true,
            auth_mode: AuthMode::Local,
            oidc_issuer: String::new(),
            oidc_audience: String::new(),
            oidc_jwks_url: String::new(),
            oidc_clock_skew_seconds: 60,
            max_body_bytes: 1024,
            max_batch_size: 8,
            timeout_ms: 1000,
            retention_max_age_days: 7,
            max_queue_depth: 4,
            inference_permits: 4,
            inference_queue_wait_ms: 0,
            inference_prepare_slots: 0,
            inference_batch_max: 1,
            inference_batch_wait_us: 0,
            inference_batch_queue: 4,
            model_variant: crate::asset::variant::ModelVariant::Plain,
            inference_input_layout: crate::runtime::layout::InputLayout::Nchw,
            inference_intra_threads: 0,
            inference_adaptive_threads: false,
            freeze_at_load: false,
            digest_cache: true,
            inference_scaled_jpeg: false,
            inference_onnx_sessions: 0,
            model_registry: concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../config/model-registry.toml"
            )
            .to_owned(),
            database_url,
            model_root: "models".to_owned(),
            max_model_bytes: 1024,
            max_loaded_models: 2,
            download_concurrency: 2,
            download_timeout_ms: 1000,
            download_idle_timeout_ms: 0,
            model_source_allowlist: vec!["models.example".to_owned()],
            max_frame_bytes: 1024,
            shutdown_timeout_ms: 1_000,
            max_size_bytes: 1024,
            rate_limit_per_minute: 60,
            decompression_max_expansion_bytes: 1024,
            tls_min_version: "1.3".to_owned(),
            cors_allowed_origin: "https://console.example".to_owned(),
            accelerator_fallback: "cpu".to_owned(),
            accelerators: Accelerators::default(),
            access_control: AccessControl::default(),
        }
    }

    #[tokio::test]
    async fn run_serves_and_stops_on_shutdown() {
        let root = std::env::temp_dir().join(format!("torviello-main-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).expect("temp");
        let database_url = format!("sqlite://{}/engine.db", root.display());
        let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel();
        let handle = tokio::spawn(async move {
            run(config(0, database_url), async {
                let _ = shutdown_rx.await;
            })
            .await
            .expect("server run");
        });
        tokio::time::sleep(Duration::from_millis(100)).await;
        let _ = shutdown_tx.send(());
        handle.await.expect("joined");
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

    /// A client that stops halfway through a request cannot hold shutdown
    /// open: `run` waits the configured grace, logs it, and still returns Ok.
    #[tokio::test]
    async fn shutdown_gives_up_on_an_unfinished_request_after_the_grace_period() {
        use tokio::io::AsyncWriteExt;

        let root = std::env::temp_dir().join(format!("torviello-grace-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).expect("temp");
        let database_url = format!("sqlite://{}/engine.db", root.display());
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .expect("free port")
            .local_addr()
            .expect("addr")
            .port();
        let mut settings = config(port, database_url);
        settings.shutdown_timeout_ms = 300;
        // Without authentication the request reaches the body reader and waits there.
        settings.auth_enabled = false;

        let sink = Sink::default();
        std::io::Write::flush(&mut sink.clone()).expect("a sink flushes");
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::WARN)
            .with_ansi(false)
            .with_writer({
                let sink = sink.clone();
                move || sink.clone()
            })
            .finish();
        let _logging = tracing::subscriber::set_default(subscriber);

        let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel();
        let handle = tokio::spawn(async move {
            run(settings, async {
                let _ = shutdown_rx.await;
            })
            .await
            .map_err(|error| error.to_string())
        });
        let mut stream = loop {
            match tokio::net::TcpStream::connect(("127.0.0.1", port)).await {
                Ok(stream) => break stream,
                Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
            }
        };
        // Headers promise 100 body bytes; three arrive, and the client waits.
        stream
            .write_all(b"POST /classify HTTP/1.1\r\nhost: x\r\ncontent-length: 100\r\n\r\nabc")
            .await
            .expect("partial request");
        tokio::time::sleep(Duration::from_millis(200)).await;

        let asked = std::time::Instant::now();
        let _ = shutdown_tx.send(());
        let outcome = tokio::time::timeout(Duration::from_secs(20), handle)
            .await
            .expect("run must return once the grace period is over")
            .expect("joined");
        assert_eq!(outcome, Ok(()));
        let waited = asked.elapsed();
        assert!(waited >= Duration::from_millis(300), "{waited:?}");
        let log = String::from_utf8(sink.0.lock().expect("sink").clone()).expect("utf8");
        assert!(log.contains("graceful shutdown timed out"), "{log}");
        drop(stream);
        std::fs::remove_dir_all(root).expect("cleanup");
    }

    /// The purge loop runs every period: an unusable store logs
    /// `audit_retention_failed` on each tick and keeps going; a working
    /// store purges without a warning.
    #[cfg(feature = "persistence")]
    #[test]
    fn the_purge_loop_logs_a_failed_purge_and_keeps_running() {
        let ((), events) = crate::runtime::test_support::capture(|| {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("runtime");
            runtime.block_on(async {
                // Never initialised: purge has no pool and fails.
                let broken = crate::persistence::AuditStore::new("sqlite::memory:", 7);
                let task = spawn_purge(broken, Duration::from_millis(20));
                tokio::time::sleep(Duration::from_millis(150)).await;
                assert!(!task.is_finished(), "a failed purge must not stop the loop");
                task.abort();
            });
        });
        let failures = events
            .iter()
            .filter(|event| event["fields"]["event"] == "audit_retention_failed")
            .count();
        assert!(failures >= 2, "one warning per tick, got {failures}");
    }

    #[cfg(feature = "persistence")]
    #[test]
    fn the_purge_loop_on_a_working_store_logs_no_failure() {
        let dir = std::env::temp_dir().join(format!("torviello-purge-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("dir");
        let url = format!("sqlite://{}/audit.db", dir.display());
        let ((), events) = crate::runtime::test_support::capture(|| {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("runtime");
            runtime.block_on(async {
                let store = crate::persistence::AuditStore::new(url, 7);
                store.initialize().await.expect("initialize");
                let task = spawn_purge(store, Duration::from_millis(20));
                tokio::time::sleep(Duration::from_millis(150)).await;
                task.abort();
            });
        });
        assert!(
            !events
                .iter()
                .any(|event| event["fields"]["event"] == "audit_retention_failed"),
            "{events:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
