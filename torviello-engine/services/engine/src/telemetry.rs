// Copyright (c) 2026 Torviello.
//! Optional OTLP export of request traces and metrics.
//!
//! Off unless `TORCH_OTLP_ENDPOINT` is set. Export runs on background threads
//! with bounded queues, so a slow or dead collector can drop telemetry but can
//! never fail or delay a request. Only the HTTP method, the matched route
//! template, the status code, the duration, and the correlation id leave the
//! process: never URLs with query strings, headers, bodies, file names, or
//! error text.
use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

use opentelemetry::metrics::{Counter, Histogram, MeterProvider as _};
use opentelemetry::propagation::{Extractor, TextMapPropagator};
use opentelemetry::trace::{Span as _, SpanKind, Status, Tracer as _, TracerProvider as _};
use opentelemetry::{Context, KeyValue};
use opentelemetry_otlp::{MetricExporter, Protocol, SpanExporter, WithExportConfig};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::metrics::SdkMeterProvider;
use opentelemetry_sdk::propagation::TraceContextPropagator;
use opentelemetry_sdk::trace::{SdkTracer, SdkTracerProvider};

use crate::error::{AppError, AppResult};

pub const ENDPOINT_ENV: &str = "TORCH_OTLP_ENDPOINT";
const SERVICE_NAME: &str = "torviello-engine";
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(3);

static TELEMETRY: OnceLock<Telemetry> = OnceLock::new();

/// What the request middleware hands over once a response exists.
pub struct RequestRecord<'a> {
    pub method: &'a str,
    pub route: &'a str,
    pub status: u16,
    pub correlation_id: &'a str,
    pub traceparent: Option<&'a str>,
    pub started: SystemTime,
    pub elapsed: Duration,
}

pub struct Telemetry {
    traces: SdkTracerProvider,
    metrics: SdkMeterProvider,
    tracer: SdkTracer,
    requests: Counter<u64>,
    duration: Histogram<f64>,
}

/// Validate an OTLP base endpoint: http or https, host present, no credentials.
pub fn parse_endpoint(raw: &str) -> AppResult<String> {
    let url = reqwest::Url::parse(raw.trim()).map_err(|_| AppError::InvalidInput)?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(AppError::InvalidInput);
    }
    Ok(url.as_str().trim_end_matches('/').to_owned())
}

/// Install process-wide telemetry when an endpoint is configured.
/// Returns `Ok(false)` when disabled.
pub fn init_from_env() -> AppResult<bool> {
    let Ok(raw) = std::env::var(ENDPOINT_ENV) else {
        return Ok(false);
    };
    if raw.trim().is_empty() {
        return Ok(false);
    }
    let base = parse_endpoint(&raw)?;
    let telemetry = build(&base)?;
    Ok(TELEMETRY.set(telemetry).is_ok())
}

fn build(base: &str) -> AppResult<Telemetry> {
    let resource = Resource::builder().with_service_name(SERVICE_NAME).build();
    let span_exporter = SpanExporter::builder()
        .with_http()
        .with_protocol(Protocol::HttpJson)
        .with_endpoint(format!("{base}/v1/traces"))
        .with_timeout(Duration::from_secs(3))
        .build()
        .map_err(|_| AppError::InvalidInput)?;
    let traces = SdkTracerProvider::builder()
        .with_batch_exporter(span_exporter)
        .with_resource(resource.clone())
        .build();
    let metric_exporter = MetricExporter::builder()
        .with_http()
        .with_protocol(Protocol::HttpJson)
        .with_endpoint(format!("{base}/v1/metrics"))
        .with_timeout(Duration::from_secs(3))
        .build()
        .map_err(|_| AppError::InvalidInput)?;
    let metrics = SdkMeterProvider::builder()
        .with_periodic_exporter(metric_exporter)
        .with_resource(resource)
        .build();
    let meter = metrics.meter(SERVICE_NAME);
    Ok(Telemetry {
        tracer: traces.tracer(SERVICE_NAME),
        requests: meter.u64_counter("http.server.requests").build(),
        duration: meter
            .f64_histogram("http.server.request.duration")
            .with_unit("s")
            .build(),
        traces,
        metrics,
    })
}

#[must_use]
pub fn global() -> Option<&'static Telemetry> {
    TELEMETRY.get()
}

struct Headers(HashMap<&'static str, String>);

impl Extractor for Headers {
    fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }

    fn keys(&self) -> Vec<&str> {
        self.0.keys().copied().collect()
    }
}

/// Parent context from a W3C `traceparent`; anything malformed yields a root.
fn parent_context(traceparent: Option<&str>) -> Context {
    let Some(value) = traceparent else {
        return Context::new();
    };
    let carrier = Headers(HashMap::from([("traceparent", value.to_owned())]));
    TraceContextPropagator::new().extract(&carrier)
}

impl Telemetry {
    /// Record one finished request. Never blocks: spans go to a bounded queue.
    pub fn record(&self, request: &RequestRecord<'_>) {
        let parent = parent_context(request.traceparent);
        let status = request.status.to_string();
        let attributes = vec![
            KeyValue::new("http.request.method", request.method.to_owned()),
            KeyValue::new("http.route", request.route.to_owned()),
            KeyValue::new("http.response.status_code", i64::from(request.status)),
            KeyValue::new("engine.correlation_id", request.correlation_id.to_owned()),
        ];
        let builder = self
            .tracer
            .span_builder(format!("{} {}", request.method, request.route))
            .with_kind(SpanKind::Server)
            .with_start_time(request.started)
            .with_attributes(attributes);
        let mut span = self.tracer.build_with_context(builder, &parent);
        if request.status >= 500 {
            span.set_status(Status::error(status));
        }
        span.end_with_timestamp(request.started + request.elapsed);
        let labels = [
            KeyValue::new("http.request.method", request.method.to_owned()),
            KeyValue::new("http.route", request.route.to_owned()),
            KeyValue::new("http.response.status_code", i64::from(request.status)),
        ];
        self.requests.add(1, &labels);
        self.duration.record(request.elapsed.as_secs_f64(), &labels);
    }

    /// Flush and stop the exporters, bounded so shutdown cannot hang.
    pub fn shutdown(&self) {
        let _ = self.traces.shutdown_with_timeout(SHUTDOWN_TIMEOUT);
        let _ = self.metrics.shutdown_with_timeout(SHUTDOWN_TIMEOUT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use opentelemetry::trace::TraceContextExt;
    use std::io::{BufRead, Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    #[test]
    fn the_traceparent_carrier_exposes_exactly_its_keys() {
        let carrier = Headers(HashMap::from([("traceparent", "00-x".to_owned())]));
        assert_eq!(carrier.keys(), ["traceparent"]);
        assert_eq!(carrier.get("traceparent"), Some("00-x"));
        assert_eq!(carrier.get("tracestate"), None);
    }

    /// Loopback OTLP collector that keeps every request body it receives.
    fn collector() -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
        let base = format!("http://{}", listener.local_addr().expect("addr"));
        let bodies = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&bodies);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let mut reader = std::io::BufReader::new(stream.try_clone().expect("clone"));
                let mut head = String::new();
                let mut length = 0_usize;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).expect("header line");
                    if line.trim().is_empty() {
                        break;
                    }
                    if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = value.trim().parse().expect("length");
                    }
                    head.push_str(&line);
                }
                let mut body = vec![0_u8; length];
                reader.read_exact(&mut body).expect("body");
                kept.lock()
                    .expect("bodies")
                    .push(format!("{head}\r\n{}", String::from_utf8_lossy(&body)));
                let _ = stream.write_all(
                    b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}",
                );
            }
        });
        (base, bodies)
    }

    #[test]
    fn a_server_error_is_exported_as_an_error_span_and_a_success_is_not() {
        let (base, bodies) = collector();
        let telemetry = build(&base).expect("telemetry");
        let record = |status: u16, route: &'static str| RequestRecord {
            method: "GET",
            route,
            status,
            correlation_id: "corr-1",
            traceparent: None,
            started: SystemTime::now(),
            elapsed: Duration::from_millis(5),
        };
        telemetry.record(&record(503, "/boom"));
        telemetry.record(&record(200, "/fine"));
        telemetry.shutdown();
        let spans = bodies
            .lock()
            .expect("bodies")
            .iter()
            .find(|body| body.starts_with("POST /v1/traces"))
            .cloned()
            .expect("a trace export reached the collector");
        let compact: String = spans.split_whitespace().collect();
        assert!(
            compact.contains("\"message\":\"503\",\"code\":2"),
            "{spans}"
        );
        assert!(
            compact.contains("GET/boom") && compact.contains("GET/fine"),
            "{spans}"
        );
        assert_eq!(
            compact.matches("\"code\":2").count(),
            1,
            "only the 503 is an error: {spans}"
        );
    }

    #[test]
    fn endpoints_must_be_plain_http_or_https_urls() {
        assert_eq!(
            parse_endpoint("http://127.0.0.1:4318/").expect("ok"),
            "http://127.0.0.1:4318"
        );
        assert_eq!(
            parse_endpoint(" https://collector.example ").expect("ok"),
            "https://collector.example"
        );
        for bad in [
            "",
            "not a url",
            "file:///etc/passwd",
            "ftp://collector",
            "http://user:pw@collector",
            "http://collector/?token=1",
            "http://collector/#frag",
        ] {
            assert!(parse_endpoint(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn traceparent_is_honoured_and_garbage_is_ignored() {
        let context = parent_context(Some(
            "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01",
        ));
        assert_eq!(
            context.span().span_context().trace_id().to_string(),
            "4bf92f3577b34da6a3ce929d0e0e4736"
        );
        for bad in [
            "",
            "garbage",
            "00-zz-00f067aa0ba902b7-01",
            "ff-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01",
        ] {
            assert!(
                !parent_context(Some(bad)).span().span_context().is_valid(),
                "{bad}"
            );
        }
        assert!(!parent_context(None).span().span_context().is_valid());
    }
}
