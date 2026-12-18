# Copyright (c) 2026 Torviello.
"""Closed-loop and open-loop load with `oha`, plus a generator-saturation check (FR4, H2)."""

from __future__ import annotations

import json
import resource
import shutil
import subprocess
import tempfile
import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

OHA = shutil.which("oha") or "oha"


class GeneratorSaturated(RuntimeError):
    """The load generator, not the server, may be the bottleneck."""


def generator_threads_for(clients: int) -> int:
    """Lane scaling of the generator's threads: 1 up to 2 clients, 2 at 8, 4 from 32 (FR-5)."""
    return 1 if clients <= 2 else 2 if clients < 32 else 4


@dataclass(frozen=True)
class LoadSpec:
    url: str
    body: bytes
    content_type: str
    concurrency: int
    warmup_s: int
    measure_s: int
    headers: dict[str, str] = field(default_factory=dict)
    rate: float | None = None  # open-loop target requests per second
    generator_threads: int = 2


@dataclass(frozen=True)
class LoadResult:
    rps: float
    p50_ms: float
    p95_ms: float
    p99_ms: float
    ok: int
    errors: int
    generator_busy: float


def parse_oha(report: dict[str, Any]) -> LoadResult:
    percentiles = report["latencyPercentiles"]
    statuses = report.get("statusCodeDistribution", {})
    ok = int(sum(count for code, count in statuses.items() if code.startswith("2")))
    failed = int(sum(count for code, count in statuses.items() if not code.startswith("2")))
    failed += int(sum(report.get("errorDistribution", {}).values()))
    return LoadResult(
        rps=float(report["summary"]["requestsPerSec"]),
        p50_ms=percentiles["p50"] * 1000,
        p95_ms=percentiles["p95"] * 1000,
        p99_ms=percentiles["p99"] * 1000,
        ok=ok,
        errors=failed,
        generator_busy=0.0,
    )


def _invoke(spec: LoadSpec, seconds: int, body_path: Path) -> tuple[dict[str, Any], float]:
    command = [
        OHA,
        "--no-tui",
        "--output-format",
        "json",
        "-z",
        f"{seconds}s",
        "-c",
        str(spec.concurrency),
        "--worker-threads",
        str(spec.generator_threads),
        "-m",
        "POST",
        "-T",
        spec.content_type,
        "-D",
        str(body_path),
        "-w",
    ]
    for name, value in spec.headers.items():
        command += ["-H", f"{name}: {value}"]
    if spec.rate is not None:
        command += ["-q", str(max(1, round(spec.rate))), "--latency-correction"]
    command.append(spec.url)
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    started = time.monotonic()
    completed = subprocess.run(command, check=False, capture_output=True, text=True)  # noqa: S603
    wall = time.monotonic() - started
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    if completed.returncode != 0:
        raise RuntimeError(f"oha failed ({completed.returncode}): {completed.stderr[-300:]}")
    cpu = (after.ru_utime - before.ru_utime) + (after.ru_stime - before.ru_stime)
    return json.loads(completed.stdout), cpu / (wall * spec.generator_threads)


def run_load(spec: LoadSpec, max_busy: float = 0.85) -> LoadResult:
    """Warm up, then measure. Raises GeneratorSaturated if the generator's own threads ran hot."""
    with tempfile.TemporaryDirectory() as directory:
        body_path = Path(directory) / "body.bin"
        body_path.write_bytes(spec.body)
        if spec.warmup_s:
            _invoke(spec, spec.warmup_s, body_path)
        report, busy = _invoke(spec, spec.measure_s, body_path)
    result = parse_oha(report)
    result = LoadResult(**{**result.__dict__, "generator_busy": round(busy, 4)})
    if busy > max_busy:
        raise GeneratorSaturated(
            f"generator used {busy:.0%} of its {spec.generator_threads} threads "
            f"(limit {max_busy:.0%})"
        )
    return result
