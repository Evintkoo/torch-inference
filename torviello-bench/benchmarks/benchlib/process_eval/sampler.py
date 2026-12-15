# Copyright (c) 2026 Torviello.
"""Per-process cost of the engine: wall time, engine CPU time and resident memory.

The engine is one OS process, so a "process" here is one engine operation (startup, a
model load, one request route, a WebSocket exchange). Each is run N times in isolation
while a background thread samples the engine's RSS; CPU is the engine's user+system
time delta over the window, so CPU % is in cores (100 % = one core busy for the window).
"""

from __future__ import annotations

import os
import statistics
import threading
import time
from collections.abc import Callable
from dataclasses import asdict, dataclass, field
from typing import Any

import psutil

SAMPLE_INTERVAL_S = 0.002


@dataclass
class ProcessResult:
    process_id: str
    name: str
    area: str
    iterations: int
    wall_ms_mean: float
    wall_ms_p50: float
    wall_ms_p95: float
    wall_ms_p99: float
    wall_ms_min: float
    wall_ms_max: float
    cpu_ms_per_op: float
    cpu_util_pct: float
    rss_before_mib: float
    rss_peak_mib: float
    rss_after_mib: float
    rss_delta_mib: float
    statuses: dict[str, int]
    load_avg_1m: float
    notes: str = ""
    stages: dict[str, Any] = field(default_factory=dict)

    def row(self) -> dict[str, Any]:
        return asdict(self)


class RssSampler:
    """Peak resident memory of the engine, sampled every SAMPLE_INTERVAL_S."""

    def __init__(self, process: psutil.Process) -> None:
        self.process, self.peak = process, 0
        self._stop = threading.Event()
        self._thread = threading.Thread(target=self._loop, daemon=True)

    def _loop(self) -> None:
        while not self._stop.is_set():
            try:
                self.peak = max(self.peak, self.process.memory_info().rss)
            except psutil.Error:
                return
            time.sleep(SAMPLE_INTERVAL_S)

    def __enter__(self) -> RssSampler:
        self.peak = self.process.memory_info().rss
        self._thread.start()
        return self

    def __exit__(self, *_: object) -> None:
        self._stop.set()
        self._thread.join()


def cpu_seconds(process: psutil.Process) -> float:
    times = process.cpu_times()
    return times.user + times.system


def percentile(values: list[float], q: float) -> float:
    ordered = sorted(values)
    if not ordered:
        return 0.0
    index = min(len(ordered) - 1, max(0, round(q * (len(ordered) - 1))))
    return ordered[index]


MIB = 1024 * 1024


def measure(  # noqa: PLR0913
    engine: psutil.Process,
    process_id: str,
    name: str,
    area: str,
    operation: Callable[[], str],
    iterations: int,
    warmup: int = 3,
    notes: str = "",
) -> ProcessResult:
    """Run `operation` (returns a status label) `iterations` times and account its cost.

    Warmup calls run first and are not counted, so one-time lazy work (first JIT pass,
    first allocation) is excluded; startup and first load are measured as their own rows.
    """
    for _ in range(warmup):
        operation()
    statuses: dict[str, int] = {}
    walls: list[float] = []
    rss_before = engine.memory_info().rss
    cpu_before = cpu_seconds(engine)
    with RssSampler(engine) as sampler:
        window_start = time.perf_counter()
        for _ in range(iterations):
            started = time.perf_counter()
            status = operation()
            walls.append((time.perf_counter() - started) * 1000)
            statuses[status] = statuses.get(status, 0) + 1
        window = time.perf_counter() - window_start
    cpu_used = cpu_seconds(engine) - cpu_before
    rss_after = engine.memory_info().rss
    return ProcessResult(
        process_id=process_id,
        name=name,
        area=area,
        iterations=iterations,
        wall_ms_mean=statistics.fmean(walls),
        wall_ms_p50=percentile(walls, 0.50),
        wall_ms_p95=percentile(walls, 0.95),
        wall_ms_p99=percentile(walls, 0.99),
        wall_ms_min=min(walls),
        wall_ms_max=max(walls),
        cpu_ms_per_op=cpu_used * 1000 / iterations,
        cpu_util_pct=100 * cpu_used / window if window else 0.0,
        rss_before_mib=rss_before / MIB,
        rss_peak_mib=sampler.peak / MIB,
        rss_after_mib=rss_after / MIB,
        rss_delta_mib=(sampler.peak - rss_before) / MIB,
        statuses=statuses,
        load_avg_1m=os.getloadavg()[0],
        notes=notes,
    )
