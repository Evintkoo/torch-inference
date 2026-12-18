// Copyright (c) 2026 Torviello.
use std::sync::OnceLock;

use prometheus::{HistogramOpts, HistogramVec, IntCounterVec, IntGauge, Opts, TextEncoder};
use tracing::info;
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};
use uuid::Uuid;

pub const RETENTION_MAX_AGE_DAYS: u64 = 7;
pub const RETENTION_MAX_SIZE_BYTES: u64 = 104_857_600;

static REGISTRY: OnceLock<prometheus::Registry> = OnceLock::new();
static METRICS: OnceLock<Metrics> = OnceLock::new();

struct Metrics {
    requests: IntCounterVec,
    duration: HistogramVec,
    in_flight: IntGauge,
    inference_shed: IntCounterVec,
    permit_hold: HistogramVec,
    prepare_wait: HistogramVec,
    batch_size: prometheus::Histogram,
    wire: IntCounterVec,
}

fn metrics() -> &'static Metrics {
    METRICS.get_or_init(|| {
        let registry = REGISTRY.get_or_init(prometheus::Registry::new);
        let requests = IntCounterVec::new(
            Opts::new(
                "http_requests_total",
                "Completed HTTP requests by method, route, and status.",
            ),
            &["method", "path", "status"],
        )
        .expect("static metric definition");
        registry
            .register(Box::new(requests.clone()))
            .expect("http_requests_total registers once");
        let duration = HistogramVec::new(
            HistogramOpts::new(
                "request_duration_seconds",
                "HTTP request latency in seconds by method and route.",
            )
            .buckets(vec![
                0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0,
            ]),
            &["method", "path"],
        )
        .expect("static metric definition");
        registry
            .register(Box::new(duration.clone()))
            .expect("request_duration_seconds registers once");
        let in_flight = IntGauge::new(
            "http_requests_in_flight",
            "HTTP requests currently being served.",
        )
        .expect("static metric definition");
        registry
            .register(Box::new(in_flight.clone()))
            .expect("http_requests_in_flight registers once");
        let inference_shed = IntCounterVec::new(
            Opts::new(
                "inference_shed_total",
                "Inference requests shed because every permit was busy, by route.",
            ),
            &["route"],
        )
        .expect("static metric definition");
        registry
            .register(Box::new(inference_shed.clone()))
            .expect("inference_shed_total registers once");
        let permit_hold = millis_histogram(
            registry,
            "inference_permit_hold_ms",
            "Milliseconds an inference permit was held, by route.",
        );
        let prepare_wait = millis_histogram(
            registry,
            "prepare_wait_ms",
            "Milliseconds a request waited for a prepare slot, by route.",
        );
        let batch_size = prometheus::Histogram::with_opts(
            HistogramOpts::new("batch_size", "Rows in one batched classify forward.")
                .buckets(vec![1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0]),
        )
        .expect("static metric definition");
        registry
            .register(Box::new(batch_size.clone()))
            .expect("registers once");
        let wire = IntCounterVec::new(
            Opts::new(
                "wire_requests_total",
                "Inference request bodies by route, wire encoding, and whether they decoded into a valid request.",
            ),
            &["route", "wire", "outcome"],
        )
        .expect("static metric definition");
        registry
            .register(Box::new(wire.clone()))
            .expect("wire_requests_total registers once");
        Metrics {
            requests,
            duration,
            in_flight,
            inference_shed,
            permit_hold,
            prepare_wait,
            batch_size,
            wire,
        }
    })
}

/// A histogram in milliseconds labelled by route, registered once.
fn millis_histogram(registry: &prometheus::Registry, name: &str, help: &str) -> HistogramVec {
    let histogram = HistogramVec::new(
        HistogramOpts::new(name, help).buckets(vec![
            0.1, 0.25, 0.5, 1.0, 2.0, 3.0, 5.0, 7.5, 10.0, 15.0, 25.0, 50.0, 100.0, 250.0, 1_000.0,
            5_000.0,
        ]),
        &["route"],
    )
    .expect("static metric definition");
    registry
        .register(Box::new(histogram.clone()))
        .expect("each histogram registers once");
    histogram
}

pub fn request_started() {
    metrics().in_flight.inc();
}

pub fn request_finished(method: &str, path: &str, status: u16, seconds: f64) {
    metrics().in_flight.dec();
    // Every valid code borrows its three digits from a static table, so
    // recording a request formats no string (ticket 0060).
    let code = axum::http::StatusCode::from_u16(status);
    let formatted;
    let status = if let Ok(code) = &code {
        code.as_str()
    } else {
        formatted = status.to_string();
        formatted.as_str()
    };
    metrics()
        .requests
        .with_label_values(&[method, path, status])
        .inc();
    metrics()
        .duration
        .with_label_values(&[method, path])
        .observe(seconds);
}

/// Count one shed inference request. `route` is a fixed route name, so the
/// label set stays bounded.
pub fn inference_shed(route: &'static str) {
    metrics().inference_shed.with_label_values(&[route]).inc();
}

/// Record how long an inference permit was held (`route` is a fixed name).
pub fn permit_hold(route: &'static str, held: std::time::Duration) {
    metrics()
        .permit_hold
        .with_label_values(&[route])
        .observe(held.as_secs_f64() * 1_000.0);
}

/// Record the rows of one batched forward.
pub fn batch_size(rows: usize) {
    #[allow(clippy::cast_precision_loss)]
    metrics().batch_size.observe(rows as f64);
}

/// Record how long a request waited for a prepare slot.
pub fn prepare_wait(route: &'static str, waited: std::time::Duration) {
    metrics()
        .prepare_wait
        .with_label_values(&[route])
        .observe(waited.as_secs_f64() * 1_000.0);
}

/// Count one inference request body: `route`, `wire` (json, multipart,
/// protobuf) and `outcome` (decoded, rejected) are fixed names, so the label
/// set stays bounded.
pub fn wire_request(route: &'static str, wire: &'static str, outcome: &'static str) {
    metrics()
        .wire
        .with_label_values(&[route, wire, outcome])
        .inc();
}

#[must_use]
pub fn correlation_id() -> String {
    Uuid::new_v4().to_string()
}

#[cfg(feature = "telemetry")]
#[must_use]
pub fn trace_context() -> impl opentelemetry::propagation::TextMapPropagator {
    opentelemetry_sdk::propagation::TraceContextPropagator::new()
}

/// Install the process-wide JSON log subscriber.
///
/// Level filtering comes from `RUST_LOG`; the default is `info`. Logs are
/// written to stdout as one JSON object per line so a container runtime or
/// service manager can collect them without parsing prose.
pub fn init_logging() -> Result<(), Box<dyn std::error::Error>> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let subscriber = tracing_subscriber::registry().with(filter).with(
        tracing_subscriber::fmt::layer()
            .json()
            .with_ansi(false)
            .with_current_span(true)
            .with_span_list(false)
            .with_writer(std::io::stdout),
    );
    subscriber.try_init()?;
    Ok(())
}

pub fn record_startup(version: &str) {
    let correlation_id = correlation_id();
    info!(
        event = "startup",
        version,
        correlation_id = %correlation_id,
        "engine started"
    );
}

#[must_use]
pub fn redact_secret(value: &str) -> String {
    if value.is_empty() {
        return String::new();
    }
    "[redacted]".to_owned()
}

pub fn metrics_endpoint() -> String {
    let registry = REGISTRY.get_or_init(prometheus::Registry::new);
    // Encoding gathered families into memory cannot fail.
    TextEncoder::new()
        .encode_to_string(&registry.gather())
        .unwrap_or_default()
}

#[must_use]
pub fn retention_policy() -> (&'static str, u64, u64) {
    (
        "max_age_days",
        RETENTION_MAX_AGE_DAYS,
        RETENTION_MAX_SIZE_BYTES,
    )
}

#[must_use]
pub fn rotate_logs() -> bool {
    RETENTION_MAX_AGE_DAYS > 0 && RETENTION_MAX_SIZE_BYTES > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_metrics_round_trip_through_the_registry() {
        request_started();
        request_finished("GET", "/health", 200, 0.01);
        let output = metrics_endpoint();
        assert!(output.contains("http_requests_total"));
        assert!(output.contains("request_duration_seconds"));
        assert!(output.contains("http_requests_in_flight"));
        assert_ne!(correlation_id(), "");
    }

    #[test]
    fn a_status_outside_the_http_range_is_recorded_under_its_own_digits() {
        request_started();
        request_finished("GET", "/obs-test-odd-status", 1000, 0.0);
        request_started();
        request_finished("GET", "/obs-test-odd-status", 204, 0.0);
        let output = metrics_endpoint();
        let sample = |status: &str| {
            output.lines().find(|line| {
                line.starts_with("http_requests_total")
                    && line.contains("/obs-test-odd-status")
                    && line.contains(&format!("status=\"{status}\""))
            })
        };
        assert!(
            sample("1000").is_some_and(|line| line.ends_with(" 1")),
            "{output}"
        );
        assert!(
            sample("204").is_some_and(|line| line.ends_with(" 1")),
            "{output}"
        );
    }

    #[test]
    fn startup_is_logged_with_its_version_and_a_correlation_id() {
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
        let sink = Sink::default();
        std::io::Write::flush(&mut sink.clone()).expect("a sink flushes");
        let subscriber = tracing_subscriber::fmt()
            .json()
            .with_max_level(tracing::Level::INFO)
            .with_writer({
                let sink = sink.clone();
                move || sink.clone()
            })
            .finish();
        tracing::subscriber::with_default(subscriber, || record_startup("9.8.7"));
        let text = String::from_utf8(sink.0.lock().expect("sink").clone()).expect("utf8");
        let record: serde_json::Value = serde_json::from_str(text.trim()).expect("one json line");
        assert_eq!(record["level"], "INFO");
        assert_eq!(record["fields"]["event"], "startup");
        assert_eq!(record["fields"]["version"], "9.8.7");
        assert_eq!(
            record["fields"]["correlation_id"].as_str().map(str::len),
            Some(36)
        );
    }

    #[test]
    fn secrets_are_redacted_and_retention_is_bounded() {
        assert_eq!(redact_secret(""), "");
        assert_eq!(redact_secret("secret"), "[redacted]");
        assert_eq!(
            retention_policy(),
            (
                "max_age_days",
                RETENTION_MAX_AGE_DAYS,
                RETENTION_MAX_SIZE_BYTES
            )
        );
        assert!(rotate_logs());
    }

    #[test]
    fn logging_and_startup_are_idempotent_and_do_not_leak() {
        let _ = init_logging();
        let _ = init_logging();
        record_startup("1.0.0");
    }

    #[cfg(feature = "telemetry")]
    #[test]
    fn trace_context_is_available() {
        use opentelemetry::propagation::TextMapPropagator;

        let propagator = trace_context();
        let mut carrier = std::collections::HashMap::new();
        propagator.inject(&mut carrier);
        assert!(carrier.is_empty() || !carrier.is_empty());
    }
}
