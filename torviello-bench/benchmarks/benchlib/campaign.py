# Copyright (c) 2026 Torviello.
"""The interleaved campaign and the verdicts (FR6, FR7, NFR1)."""

from __future__ import annotations

import copy
import json
import logging
import os
import tempfile
from collections.abc import Callable
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

from benchlib import hostgate
from benchlib.contenders.base import Config
from benchlib.measure import (
    ContenderFailed,
    ParityResult,
    footprint_bytes,
    idle_rss,
    measure_cell,
    parity_gate,
)
from benchlib.stats import BeatRule, beat_verdict, latin_square, median
from benchlib.workloads import Workload

LOG = logging.getLogger(__name__)
RULE = BeatRule(margin=1.05, alpha=0.05)
QUIET_WAIT_S = 600
MAX_VOIDS = 6  # a round that keeps being contaminated is a busy host, not bad luck


@dataclass
class Protocol:
    runs: int = 5
    warmup_s: int = 2
    measure_s: int = 10
    concurrencies: tuple[int, ...] = (1, 2)  # one at a time, and the full 2-core load
    burn_in: int = 1  # discarded rounds before the measured runs (AC-BENCH-09, ticket 0066)


@dataclass
class State:
    """Everything measured so far; saved after every group so a crash loses nothing."""

    cells: dict[str, list[dict[str, float]]]
    parity: dict[str, dict[str, Any]]
    group: dict[str, dict[str, float]]
    failures: list[dict[str, str]]
    hosts: list[dict[str, Any]]
    done: list[str]
    skipped: list[str]
    burn_in: dict[str, list[dict[str, float]]] = field(default_factory=dict)
    burn_in_hosts: list[dict[str, Any]] = field(default_factory=list)
    voided: list[dict[str, Any]] = field(default_factory=list)  # rounds thrown away for load

    @classmethod
    def empty(cls) -> State:
        return cls({}, {}, {}, [], [], [], [])

    @classmethod
    def load(cls, path: Path) -> State:
        if not path.exists():
            return cls.empty()
        return cls(**{"skipped": [], **json.loads(path.read_text(encoding="utf-8"))})

    def save(self, path: Path) -> None:
        path.write_text(json.dumps(self.__dict__), encoding="utf-8")


def cell_key(workload: str, contender: str, concurrency: int) -> str:
    return f"{workload}|{contender}|{concurrency}"


def wait_for_quiet(limits: hostgate.HostLimits) -> dict[str, Any]:
    """Refuse a busy host, but give it up to QUIET_WAIT_S to settle between runs."""
    import time

    deadline = time.monotonic() + QUIET_WAIT_S
    while True:
        try:
            return hostgate.check(limits)
        except hostgate.HostBusy:
            if time.monotonic() > deadline:
                raise
            time.sleep(15)


def run_group(
    contender: Any,
    workload: Workload,
    config: Config,
    models: list[str],
    protocol: Protocol,
    golden: Any,
    state: State,
    run: int,
    record: bool = True,
) -> None:
    """One contender on one workload for one round; a round with `record=False` is burn-in."""
    key = f"{run}|{contender.id}|{workload.id}"
    if key in state.done:
        return
    with tempfile.TemporaryDirectory() as directory:
        handle = None
        try:
            handle = contender.start(Path(directory), config, models)
            rss = idle_rss(handle)
            gate: ParityResult = parity_gate(contender, handle, workload, golden)
            state.parity[f"{workload.id}|{contender.id}"] = gate.__dict__
            state.group[f"{workload.id}|{contender.id}"] = {
                "idle_rss_bytes": rss,
                "ready_ms": handle.ready_ms,
            }
            for concurrency in protocol.concurrencies:
                if getattr(contender, "sheds_when_full", False) and concurrency > config.workers:
                    note = f"{contender.id} {workload.id} c={concurrency}: skipped (sheds)"
                    if note not in state.skipped:
                        state.skipped.append(note)
                    continue
                row = measure_cell(
                    contender,
                    handle,
                    workload,
                    concurrency,
                    protocol.warmup_s,
                    protocol.measure_s,
                )
                cell = cell_key(workload.id, contender.id, concurrency)
                target = state.cells if record else state.burn_in
                target.setdefault(cell, []).append(row)
        except (ContenderFailed, TimeoutError, OSError, RuntimeError) as error:
            state.failures.append(
                {
                    "run": str(run),
                    "contender": contender.id,
                    "workload": workload.id,
                    "error": str(error),
                }
            )
        finally:
            if handle is not None:
                contender.stop(handle)
    state.done.append(key)


def current_load1() -> float:
    return os.getloadavg()[0]


def run_campaign(
    contenders: dict[str, Any],
    tuned: dict[str, dict[str, Config]],
    workloads: list[Workload],
    models: list[str],
    protocol: Protocol,
    golden: Any,
    state_path: Path,
    limits: hostgate.HostLimits,
    group_fn: Callable[..., None] = run_group,
    wait: Callable[[hostgate.HostLimits], dict[str, Any]] = wait_for_quiet,
    load_probe: Callable[[], float] = current_load1,
) -> State:
    """Interleaved rounds. A round whose host load passed `limits.max_load1` at any point is
    VOIDED (none of its rows kept) and repeated; state is saved only after a clean round."""
    state = State.load(state_path)
    ids = sorted(contenders)
    for run in range(protocol.burn_in + protocol.runs):
        record = run >= protocol.burn_in
        todo = [
            (cid, workload)
            for cid in latin_square(ids, run)
            for workload in workloads
            if f"{run}|{cid}|{workload.id}" not in state.done
        ]
        if not todo:
            continue
        for attempt in range(MAX_VOIDS + 1):
            work = copy.deepcopy(state)
            host = {"run": run - protocol.burn_in if record else run, **wait(limits)}
            (work.hosts if record else work.burn_in_hosts).append(host)
            peak = float(host.get("load1", 0.0))
            for cid, workload in todo:
                group_fn(
                    contenders[cid],
                    workload,
                    tuned[cid][workload.id],
                    models,
                    protocol,
                    golden,
                    work,
                    run,
                    record,
                )
                peak = max(peak, load_probe())
                if peak > limits.max_load1:
                    break
            if peak <= limits.max_load1:
                state = work
                state.save(state_path)
                break
            state.voided.append(
                {
                    "run": run,
                    "attempt": attempt,
                    "peak_load1": round(peak, 2),
                    "record": record,
                }
            )
            state.save(state_path)
            LOG.info("round_void run=%d attempt=%d peak_load1=%.2f", run, attempt, peak)
        else:
            raise hostgate.HostBusy(f"round {run} voided {MAX_VOIDS + 1} times by host load")
    return state


def summarize(runs: list[dict[str, float]]) -> dict[str, Any]:
    keys = ("rps", "p50_ms", "p95_ms", "p99_ms")
    return {
        "runs": [{k: r[k] for k in (*keys, "errors")} for r in runs],
        "median": {k: round(median([r[k] for r in runs]), 3) for k in keys},
        "min_rps": min(r["rps"] for r in runs),
        "max_rps": max(r["rps"] for r in runs),
        "rss_peak_mb": round(max(r["rss_peak_bytes"] for r in runs) / 1e6, 1),
    }


def verdicts(
    state: State,
    workloads: list[Workload],
    rivals: list[str],
    subject: str,
    concurrencies: tuple[int, ...],
) -> list[dict[str, Any]]:
    """Per (workload, concurrency): the fastest valid rival and the beat decision (FR7)."""
    out: list[dict[str, Any]] = []
    for workload in workloads:
        for concurrency in concurrencies:
            engine = state.cells.get(cell_key(workload.id, subject, concurrency))
            if state.parity.get(f"{workload.id}|{subject}", {}).get("verdict") != "pass":
                continue
            candidates = {
                rival: runs
                for rival in rivals
                if (runs := state.cells.get(cell_key(workload.id, rival, concurrency)))
                and state.parity.get(f"{workload.id}|{rival}", {}).get("verdict") == "pass"
            }
            if not engine or not candidates:
                continue
            fastest = max(
                candidates,
                key=lambda rival: median([r["rps"] for r in candidates[rival]]),
            )
            rival_runs = candidates[fastest]
            verdict = beat_verdict(
                [r["rps"] for r in engine],
                [r["rps"] for r in rival_runs],
                [r["p99_ms"] for r in engine],
                [r["p99_ms"] for r in rival_runs],
                RULE,
            )
            out.append(
                {
                    "workload": workload.id,
                    "concurrency": concurrency,
                    "fastest_rival": fastest,
                    "engine_rps": round(median([r["rps"] for r in engine]), 2),
                    "rival_rps": round(median([r["rps"] for r in rival_runs]), 2),
                    "ratio": round(verdict.ratio, 3),
                    "p_value": round(verdict.p_value, 4),
                    "engine_p99_ms": round(verdict.engine_p99, 3),
                    "rival_p99_ms": round(verdict.rival_p99, 3),
                    "beat": verdict.beat,
                }
            )
    return out


__all__ = [
    "Protocol",
    "State",
    "run_campaign",
    "summarize",
    "verdicts",
    "footprint_bytes",
]
