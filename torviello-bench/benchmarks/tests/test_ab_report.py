# Copyright (c) 2026 Torviello.
"""Ticket 0061: the A/B comparison only claims a difference when the arms are separated."""

from __future__ import annotations

import pytest
from benchlib import ab_report


def result(p50: float, p99: float, rps: float, rss: int, binary: int) -> dict:
    return {
        "latency": {
            "concurrency_1": {"p50_ms": p50, "p99_ms": p99},
            "concurrency_8": {"throughput_rps": rps},
        },
        "memory": {"peak_rss_bytes": rss},
        "artifacts": {"binary_bytes": binary},
    }


A = [result(2.0, 4.0, 1000, 100, 1000), result(2.1, 4.2, 990, 101, 1000), result(2.05, 4.1, 1010, 99, 1000)]


def by_metric(rows: list[ab_report.Row]) -> dict[str, ab_report.Row]:
    return {r.metric: r for r in rows}


def test_a_separated_improvement_is_called_better_and_a_regression_worse() -> None:
    b = [result(1.5, 3.0, 1300, 130, 1200), result(1.55, 3.1, 1290, 131, 1200), result(1.45, 2.9, 1310, 129, 1200)]
    rows = by_metric(ab_report.compare(A, b))
    assert rows["p99 latency, 1 at a time (ms)"].verdict == "better"
    assert rows["throughput, 8 at once (req/s)"].verdict == "better"
    assert rows["peak memory (bytes)"].verdict == "worse"
    assert rows["binary size (bytes)"].verdict == "worse"
    assert rows["p50 latency, 1 at a time (ms)"].change_percent < -20


def test_overlapping_arms_make_no_claim() -> None:
    b = [result(2.0, 4.0, 1000, 100, 1000), result(2.2, 4.3, 980, 102, 1000), result(2.05, 4.1, 1005, 99, 1000)]
    for row in ab_report.compare(A, b):
        assert row.verdict == "overlap: no claim"


def test_the_table_names_both_arms_and_every_metric() -> None:
    text = ab_report.render(ab_report.compare(A, A), (3, 3))
    assert "Arm A: 3 runs, arm B: 3 runs" in text
    for metric in ab_report.METRICS:
        assert metric in text


def test_an_empty_arm_is_refused() -> None:
    with pytest.raises(ValueError):
        ab_report.compare([], A)
