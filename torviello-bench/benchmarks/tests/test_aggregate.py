# Copyright (c) 2026 Torviello.
"""Ticket 0003, FR4: a report is the median of at least three runs, with spread."""

from __future__ import annotations

import copy
import json
import subprocess
import sys
from pathlib import Path

import pytest
from benchlib import aggregate
from benchlib.paths import REPO_ROOT


def run(p95: float, commit: str = "abc", device: str = "metal") -> dict:
    return {
        "device": device,
        "revision": {"commit": commit, "dirty": False},
        "passed": True,
        "latency": {
            "concurrency_1": {"p50_ms": 4.0, "p95_ms": p95, "p99_ms": 12.0, "max_ms": 20.0},
            "concurrency_8": {"throughput_rps": 900.0},
        },
        "cold_start": {"process_to_live_ms": 1.0, "process_to_ready_ms": 2.0, "load_ms": 3.0},
        "idle": {"rss_bytes": 100, "cpu_percent": 0.5},
        "memory": {"peak_rss_bytes": 200},
        "device_memory": {"peak_bytes": 300, "source": "test"},
        "artifacts": {
            "artifact_bytes": 1,
            "binary_bytes": 1,
            "model_bytes": 1,
            "dependency_count": 1,
            "runtime_libraries_bytes": 1,
        },
        "quality": {"accuracy": 1.0},
        "parity": {"max_abs_diff": 0.001},
    }


def test_three_runs_report_median_and_spread() -> None:
    report = aggregate.aggregate([run(8.0), run(10.0), run(9.0)])
    p95 = report["metrics"]["p95_latency_ms"]
    assert p95["median"] == 9.0
    assert (p95["min"], p95["max"]) == (8.0, 10.0)
    assert p95["spread_percent"] == pytest.approx((10.0 - 8.0) / 9.0 * 100)
    assert p95["values"] == [8.0, 10.0, 9.0]
    assert report["runs"] == 3
    assert report["device"] == "metal"
    assert report["metrics"]["device_memory_peak_bytes"]["median"] == 300


def test_fewer_than_three_runs_is_refused() -> None:
    with pytest.raises(aggregate.TooFewRunsError, match="3"):
        aggregate.aggregate([run(8.0), run(9.0)])


def test_runs_from_different_revisions_or_devices_are_refused() -> None:
    with pytest.raises(aggregate.MixedRunsError):
        aggregate.aggregate([run(8.0), run(9.0), run(9.0, commit="def")])
    with pytest.raises(aggregate.MixedRunsError):
        aggregate.aggregate([run(8.0), run(9.0), run(9.0, device="vulkan")])


def test_a_failed_or_dirty_run_is_refused() -> None:
    failed = run(9.0)
    failed["passed"] = False
    with pytest.raises(aggregate.MixedRunsError, match="failed"):
        aggregate.aggregate([run(8.0), run(9.0), failed])
    dirty = copy.deepcopy(run(9.0))
    dirty["revision"]["dirty"] = True
    with pytest.raises(aggregate.MixedRunsError, match="dirty"):
        aggregate.aggregate([run(8.0), run(9.0), dirty])


def test_cli_writes_the_report_and_exits_1_on_too_few_runs(tmp_path: Path) -> None:
    paths = []
    for index, p95 in enumerate((8.0, 10.0, 9.0), start=1):
        path = tmp_path / f"run-{index}.json"
        path.write_text(json.dumps(run(p95)))
        paths.append(str(path))
    out = tmp_path / "analysis.json"
    script = str(Path(aggregate.__file__))
    done = subprocess.run(  # noqa: S603
        [sys.executable, script, "--output", str(out), *paths],
        check=False,
        capture_output=True,
        text=True,
        cwd=REPO_ROOT,
    )
    assert done.returncode == 0, done.stdout + done.stderr
    assert json.loads(out.read_text())["metrics"]["p95_latency_ms"]["median"] == 9.0
    short = subprocess.run(  # noqa: S603
        [sys.executable, script, "--output", str(out), *paths[:2]],
        check=False,
        capture_output=True,
        text=True,
        cwd=REPO_ROOT,
    )
    assert short.returncode == 1
