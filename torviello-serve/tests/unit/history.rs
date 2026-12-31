// Copyright (c) 2026 Torviello.

use torviello_serve::domain::history::{History, Sample, Task, reason};

const NOW: u64 = 10_000_000_000;

fn sample(at: u64, model: &str, millis: f64, status: u16) -> Sample {
    Sample {
        at,
        model: Some(model.into()),
        route: Task::Classification,
        millis,
        status,
        request_id: Some(format!("id-{at}")),
        error: (status >= 400).then(|| "Not Found".into()),
    }
}

#[test]
fn a_point_has_exact_percentiles_its_rate_and_errors() {
    let history = History::default();
    // Sixty minutes give sixty points of one minute; all these are in the last.
    for millis in (1..=200).rev() {
        let status = if millis <= 3 { 500 } else { 200 };
        history.record(sample(NOW - 1_000, "a", f64::from(millis), status));
    }
    let points = history.series(NOW, 60, None);
    assert_eq!(points.len(), 60);
    let last = points.last().unwrap();
    assert_eq!(last.at, NOW);
    assert_eq!(points[0].at, NOW - 59 * 60_000);
    assert!((last.rps - 200.0 / 60.0).abs() < 1e-9, "{}", last.rps);
    assert_eq!(
        (last.p50_ms, last.p99_ms, last.errors),
        (Some(100.0), Some(198.0), 3)
    );
    let quiet = &points[0];
    assert_eq!(
        (quiet.rps, quiet.p50_ms, quiet.p99_ms, quiet.errors),
        (0.0, None, None, 0)
    );
    assert_eq!((quiet.memory_bytes, quiet.queue), (None, None));
}

#[test]
fn points_follow_the_window_and_the_model_asked_for() {
    let history = History::default();
    history.record(sample(NOW - 61 * 60_000, "old", 1.0, 200));
    history.record(sample(NOW - 30 * 60_000, "a", 2.0, 200));
    history.record(sample(NOW - 500, "b", 4.0, 404));
    history.record(sample(NOW, "a", 8.0, 200));
    let minute = history.series(NOW, 1, None);
    assert_eq!(minute.len(), 60);
    assert_eq!(
        (minute[59].at, minute[59].errors, minute[59].p99_ms),
        (NOW, 1, Some(8.0))
    );
    assert!((minute[59].rps - 2.0).abs() < 1e-9);
    let only_a = history.series(NOW, 60, Some("a"));
    let answered: f64 = only_a.iter().map(|point| point.rps * 60.0).sum();
    assert!((answered - 2.0).abs() < 1e-9, "{answered}");
    let models = history.models(NOW, 60);
    let found: Vec<_> = models
        .iter()
        .map(|m| (m.id.as_str(), m.requests, m.errors, m.p50_ms, m.p99_ms))
        .collect();
    assert_eq!(
        found,
        [
            ("a", 2, 0, Some(2.0), Some(8.0)),
            ("b", 1, 1, Some(4.0), Some(4.0))
        ]
    );
}

#[test]
fn memory_is_the_last_and_queue_the_longest_seen_in_a_point() {
    let history = History::default();
    history.gauge(NOW - 30_000, Some(10), 3);
    history.gauge(NOW - 1_000, Some(20), 1);
    let last = history.series(NOW, 60, None).pop().unwrap();
    assert_eq!((last.memory_bytes, last.queue), (Some(20), Some(3)));
}

#[test]
fn no_more_than_the_limit_of_samples_is_kept() {
    let history = History::default();
    for n in 0..100_001_u32 {
        history.record(sample(NOW - 1_000, "a", f64::from(n), 200));
    }
    assert_eq!(history.models(NOW, 60)[0].requests, 100_000);
}

#[test]
fn requests_are_the_newest_thousand_with_rising_numbers() {
    let history = History::default();
    let (none, next) = history.requests(None, 200);
    assert!(none.is_empty() && next == 0);
    for n in 1..=1_100_u64 {
        history.record(sample(NOW + n, "a", 1.0, 200));
    }
    let (newest, next) = history.requests(None, 200);
    assert_eq!(
        (newest.len(), newest[0].seq, newest[199].seq, next),
        (200, 901, 1_100, 1_100)
    );
    let (from, next) = history.requests(Some(0), 1_000);
    assert_eq!((from.len(), from[0].seq, next), (1_000, 101, 1_100));
    let (some, next) = history.requests(Some(500), 2);
    assert_eq!((some[0].seq, some[1].seq, next), (501, 502, 502));
    assert_eq!(history.requests(Some(1_100), 200).1, 1_100);
    let first = &some[0];
    assert_eq!(
        first.sample.request_id.as_deref(),
        Some(format!("id-{}", NOW + 501).as_str())
    );
}

#[test]
fn a_number_from_before_a_restart_of_serve_skips_nothing() {
    let history = History::default();
    assert_eq!(history.requests(Some(7), 200).1, 0);
    for n in 1..=3 {
        history.record(sample(NOW + n, "a", 1.0, 200));
    }
    let (found, next) = history.requests(Some(5_000), 200);
    assert_eq!((found.len(), next), (3, 3));
}

#[test]
fn gauges_stay_bounded_when_the_clock_is_set_back() {
    let history = History::default();
    history.gauge(NOW, Some(1), 0);
    for _ in 0..3_000 {
        history.gauge(NOW - 7_200_000, Some(2), 0);
    }
    let last = history.series(NOW, 60, None).pop().unwrap();
    assert_eq!(last.memory_bytes, None, "the oldest was to go");
}

#[test]
fn points_narrower_than_the_sampling_show_no_false_gaps() {
    let history = History::default();
    for n in 0..=30 {
        history.gauge(NOW - 60_000 + n * 2_000, Some(n), 1);
    }
    for point in history.series(NOW, 1, None) {
        assert!(
            point.memory_bytes.is_some() && point.queue.is_some(),
            "{point:?}"
        );
    }
    let history = History::default();
    history.gauge(NOW - 30_000, Some(1), 1);
    let points = history.series(NOW, 1, None);
    assert_eq!(points[29].memory_bytes, Some(1));
    assert_eq!(points[40].memory_bytes, None, "a real gap stays one");
}

#[test]
fn a_reason_is_one_line_of_bounded_length() {
    assert_eq!(reason("no\r\nsuch\u{7}model"), "no  such model");
    assert_eq!(reason(&"é".repeat(500)).chars().count(), 200);
}
