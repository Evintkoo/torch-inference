# Copyright (c) 2026 Torviello.
"""Measure one (contender, workload) group: parity first, then timed cells (FR3, FR4, FR9)."""

from __future__ import annotations

import subprocess
import threading
import time
from dataclasses import asdict, dataclass
from pathlib import Path

from benchlib import client, verify
from benchlib.contenders.base import MEMORY_BUDGET_BYTES, Handle, descendants
from benchlib.loadgen import GeneratorSaturated, LoadSpec, run_load
from benchlib.workloads import Workload, request_for

PS = "/bin/ps"
PARITY_SAMPLES = 4
MAX_ERROR_RATE = 0.001  # a cell with more failed requests than this is invalid


class ContenderFailed(RuntimeError):
    """A contender died or errored during a cell (F6): the campaign fails and names it."""


def rss_bytes(pids: list[int]) -> int:
    out = subprocess.run(  # noqa: S603
        [PS, "-o", "rss=", "-p", ",".join(str(pid) for pid in pids)],
        check=False, capture_output=True, text=True,
    ).stdout  # fmt: skip
    return sum(int(value) for value in out.split()) * 1024


def enforce_memory(name: str, peak_bytes: int, budget: int = MEMORY_BUDGET_BYTES) -> None:
    """A contender that outgrows the memory budget fails its cell (F9); it is never ranked."""
    if peak_bytes > budget:
        raise ContenderFailed(
            f"{name}: peak {peak_bytes / 2**30:.2f} GiB exceeds {budget / 2**30:.0f} GiB"
        )


class TreeRss:
    """Sums resident memory over the contender's process tree, sampled in the background.

    `ps` counts pages shared between forked workers once per process, so a multi-process
    server is slightly over-counted; the report states this.
    """

    def __init__(self, handle: Handle, interval: float = 0.25) -> None:
        self.handle, self.interval, self.peak = handle, interval, 0
        self._stop = threading.Event()
        self._thread = threading.Thread(target=self._loop, daemon=True)

    def _loop(self) -> None:
        while not self._stop.is_set():
            pids = sorted(set(descendants(self.handle.process.pid)) | set(self.handle.extra_pids))
            self.peak = max(self.peak, rss_bytes(pids))
            time.sleep(self.interval)

    def __enter__(self) -> TreeRss:
        self._thread.start()
        return self

    def __exit__(self, *_: object) -> None:
        self._stop.set()
        self._thread.join()


def idle_rss(handle: Handle, seconds: float = 2.0) -> int:
    time.sleep(seconds)
    return rss_bytes(sorted(set(descendants(handle.process.pid)) | set(handle.extra_pids)))


def path_for(contender: object, route: str) -> str:
    mapper = getattr(contender, "path_for", None)
    return mapper(route) if mapper else route


@dataclass(frozen=True)
class ParityResult:
    verdict: str
    max_abs_diff: float
    top1_agree: bool
    reason: str = ""


def parity_gate(
    contender: object, handle: Handle, workload: Workload, golden: object
) -> ParityResult:
    """Send the first corpus requests and compare with the golden pipeline output."""
    worst, reason = 0.0, ""
    for index in range(PARITY_SAMPLES):
        request = request_for(workload, index)
        status, payload, kind = golden(request.route, request.body, request.content_type)
        got = client.post(
            handle.port,
            path_for(contender, request.route),
            request.body,
            request.content_type,
            headers=handle.headers,
        )
        verdict = verify.compare(status, payload, got[0], got[1], kind or got[2])
        worst = max(worst, verdict.max_abs_diff)
        if not verdict.ok:
            reason = f"#{index}: {verdict.reason}"
            break
    ok = not reason
    return ParityResult("pass" if ok else "reject", worst, ok, reason)


def measure_cell(
    contender: object,
    handle: Handle,
    workload: Workload,
    concurrency: int,
    warmup_s: int,
    measure_s: int,
) -> dict[str, float]:
    """One timed cell. Raises ContenderFailed on a dead server or too many errors."""
    request = request_for(workload, 0)
    url = handle.base_url + path_for(contender, request.route)
    spec = LoadSpec(
        url,
        request.body,
        request.content_type,
        concurrency,
        warmup_s,
        measure_s,
        headers=dict(handle.headers),
    )
    try:
        with TreeRss(handle) as sampler:
            result = run_load(spec)
    except GeneratorSaturated:
        raise
    except Exception as error:  # noqa: BLE001
        raise ContenderFailed(f"{handle.name} {workload.id} c={concurrency}: {error}") from error
    if handle.process.poll() is not None:
        raise ContenderFailed(f"{handle.name} exited during {workload.id} c={concurrency}")
    total = result.ok + result.errors
    if total == 0 or result.errors / total > MAX_ERROR_RATE:
        raise ContenderFailed(
            f"{handle.name} {workload.id} c={concurrency}: "
            f"{result.errors} of {total} requests failed"
        )
    enforce_memory(handle.name, sampler.peak)
    row = asdict(result)
    row["rss_peak_bytes"] = sampler.peak
    return row


def footprint_bytes(paths: list[Path]) -> int:
    """Disk footprint of the files a contender needs to run (FR9 artifact size)."""
    total = 0
    for root in paths:
        if root.is_file():
            total += root.stat().st_size
        elif root.is_dir():
            total += sum(item.stat().st_size for item in root.rglob("*") if item.is_file())
    return total
