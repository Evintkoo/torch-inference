# Copyright (c) 2026 Torviello.
"""Raw in-process forward passes, no HTTP: isolates the model runtime (torch, ONNX Runtime)."""

from __future__ import annotations

import threading
import time
from typing import Any

import numpy as np
from pipelines import corpus, registry
from pipelines.runtime import OrtRuntime, TorchRuntime

from benchlib.contenders.base import BUDGET_CORES
from benchlib.stats import median
from benchlib.workloads import Workload

BUDGET = BUDGET_CORES


def _forward_input(model_id: str) -> np.ndarray:
    return np.ascontiguousarray(corpus.model_inputs(model_id)[0], dtype=np.float32)


def _percentile(values: list[float], fraction: float) -> float:
    ordered = sorted(values)
    return ordered[min(len(ordered) - 1, int(fraction * len(ordered)))]


def bench(
    kind: str, workload: Workload, concurrency: int, warmup_s: float, measure_s: float
) -> dict[str, Any]:
    """Forward-only throughput with min(concurrency, 4) threads sharing the 4-core budget."""
    if workload.model_id == registry.TENSOR_MODEL:
        raise ValueError("no HTTP route for this model")
    workers = min(concurrency, BUDGET)
    runtimes = [
        (OrtRuntime if kind == "ort" else TorchRuntime)(max(1, BUDGET // workers))
        for _ in range(workers)
    ]
    x = _forward_input(workload.model_id)
    for runtime in runtimes:
        runtime.forward(workload.model_id, x)
    latencies: list[list[float]] = [[] for _ in runtimes]
    stop_warm, stop = time.monotonic() + warmup_s, time.monotonic() + warmup_s + measure_s

    def loop(index: int) -> None:
        runtime = runtimes[index]
        while (now := time.monotonic()) < stop:
            started = time.perf_counter()
            runtime.forward(workload.model_id, x)
            if now >= stop_warm:
                latencies[index].append((time.perf_counter() - started) * 1000)

    threads = [threading.Thread(target=loop, args=(i,)) for i in range(workers)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    flat = [value for per in latencies for value in per]
    return {
        "rps": len(flat) / measure_s,
        "p50_ms": median(flat),
        "p95_ms": _percentile(flat, 0.95),
        "p99_ms": _percentile(flat, 0.99),
        "ok": len(flat),
        "errors": 0,
        "generator_busy": 0.0,
        "rss_peak_bytes": 0,
    }
