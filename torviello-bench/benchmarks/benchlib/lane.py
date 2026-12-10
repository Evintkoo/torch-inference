# Copyright (c) 2026 Torviello.
"""The 1/2/8/32/128-client lane: class verdicts over 7 paired runs behind an A/A gate (FR-1..5, 14).

Pure judging functions (`lane_verdict`, `zero_check`, `aa_gate`, `cell_seconds`) are separate from
the orchestration (`cmd_lane`), which needs a quiet host and live contenders.
"""

from __future__ import annotations

import argparse
import http.client
import json
import logging
import math
import re
import sys
import tempfile
from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass, replace
from pathlib import Path
from typing import TYPE_CHECKING, Any

from benchlib import hostgate
from benchlib.contenders.base import Config, Handle
from benchlib.frozen import T_CELL_MAX
from benchlib.loadgen import GeneratorSaturated, LoadSpec, generator_threads_for, run_load
from benchlib.stats import latin_square, median

__all__ = [
    "generator_threads_for"
]  # re-exported: the lane's generator scaling table lives in loadgen

if TYPE_CHECKING:
    from benchlib.workloads import Workload

LOG = logging.getLogger(__name__)

LANE_CONCURRENCIES = (1, 2, 8, 32, 128)
LANE_RUNS = T_LANE_RUNS = 7
T_LANE_SPREAD = 0.10
T_SAMPLES = 1000
T_AA_LO, T_AA_HI = 0.97, 1.03
MIN_CELL_S = 12
MAX_VOIDS = 6
EXIT_FAILED, EXIT_REFUSED = 1, 2
CROSSCHECK_CONCURRENCIES = (1, 2, 8, 32)  # ResNet-18 only: about 100 rps, within Python threads

# Literal, never derived from results (FR-2): w1..w6 are the demo models plus ResNet-18.
CELL_CLASS: Mapping[str, str] = {
    "w1": "overhead",
    "w2": "compute",
    "w3": "overhead",
    "w4": "overhead",
    "w5": "overhead",
    "w6": "overhead",
    "w7": "compute",
    "w8": "compute",
    "w9": "compute",
}

# FR-5: the queue limits are numbers in the lane config, so no cell can shed (T_LIMIT is empty).
LANE_ENGINE_ENV = {
    "TORCH_INFERENCE_QUEUE_WAIT_MS": "10000",
    "INFERENCE_MAX_QUEUE_DEPTH": "256",
}


@dataclass(frozen=True)
class ClassBar:
    ratio_median: float
    ratio_run: float
    p99_ratio: float


CLASS_BARS = {
    "compute": ClassBar(1.10, 1.05, 1.00),  # T_RATIO_C, T_RATIO_C_RUN, T_P99_C
    "overhead": ClassBar(5.0, 4.0, 0.5),  # T_RATIO_O, T_RATIO_O_RUN, T_P99_O
}


@dataclass(frozen=True)
class RunCell:
    """One contender, one cell, one run. `errors` counts non-2xx and transport errors."""

    rps: float
    p50_ms: float
    p95_ms: float
    p99_ms: float
    ok: int
    errors: int
    shed: int = 0  # `inference_shed_total` delta (engine only)
    http_429: int = 0

    @property
    def ok_rps(self) -> float:
        """Throughput of the successful requests only (a rival cannot win by erroring)."""
        total = self.ok + self.errors
        return self.rps * self.ok / total if total else 0.0


@dataclass(frozen=True)
class CellVerdict:
    cls: str
    ratio_median: float
    ratio_min: float
    p99_ratio_median: float
    engine_spread: float
    won: bool
    fastest_rival: str
    rival_failed: bool
    latency: str = "p99"


def workload_class(workload_id: str) -> str:
    return CELL_CLASS[workload_id.split("-")[0]]


def _spread(values: Sequence[float]) -> float:
    return (max(values) - min(values)) / median(values)


def lane_verdict(
    cls: str,
    engine: Sequence[RunCell],
    rivals: Mapping[str, Sequence[RunCell]],
    *,
    p95: bool = False,
) -> CellVerdict:
    """FR-2: median and every run against the class bar; the rival is fixed by its median."""
    if cls not in CLASS_BARS:
        raise ValueError(f"unknown class {cls!r}")
    if not rivals or any(len(s) != LANE_RUNS for s in (engine, *rivals.values())):
        raise ValueError(f"every series needs exactly {LANE_RUNS} runs and a rival")
    bar = CLASS_BARS[cls]
    fastest = max(rivals, key=lambda name: median([r.ok_rps for r in rivals[name]]))
    rival = rivals[fastest]
    ratios = [
        e.rps / r.ok_rps if r.ok_rps else math.inf for e, r in zip(engine, rival, strict=True)
    ]
    tail = (lambda c: c.p95_ms) if p95 else (lambda c: c.p99_ms)
    p99_ratio = median([tail(e) for e in engine]) / median([tail(r) for r in rival])
    spread = _spread([e.rps for e in engine])
    clean = all(not e.errors and not e.shed and not e.http_429 for e in engine)
    won = (
        clean
        and spread <= T_LANE_SPREAD  # FR-3: an unstable cell counts as not won
        and median(ratios) >= bar.ratio_median
        and min(ratios) >= bar.ratio_run
        and p99_ratio <= bar.p99_ratio
    )
    return CellVerdict(
        cls,
        median(ratios),
        min(ratios),
        p99_ratio,
        spread,
        won,
        fastest,
        any(r.errors for s in rivals.values() for r in s),
        "p95" if p95 else "p99",
    )


def zero_check(cell: RunCell, shed_delta: int) -> list[str]:
    """FR-4: every failed, shed or 429 request is a named violation; nothing is exempt."""
    found = []
    if cell.errors:
        found.append(f"failed requests: {cell.errors}")
    if cell.http_429:
        found.append(f"HTTP 429 responses: {cell.http_429}")
    if shed_delta:
        found.append(f"inference_shed_total delta: {shed_delta}")
    return found


def require_zero(cells: Mapping[tuple[str, int], RunCell]) -> None:
    """FR-4/H3 (F2): any failed, shed or 429 engine request stops the lane in phase `check_shed`.

    A rival's errors are not checked here: they set `rival_failed` in the verdict (FR-2).
    """
    for (name, clients), found in cells.items():
        if name == "engine" and (violations := zero_check(found, found.shed)):
            raise LaneStopped(f"engine c={clients}: {'; '.join(violations)}", "check_shed")


def parse_shed_total(text: str) -> int:
    """Sum of `inference_shed_total` over its route labels in Prometheus text."""
    pattern = re.compile(r"^inference_shed_total(?:\{[^}]*\})?\s+([0-9.]+)", re.MULTILINE)
    return int(sum(float(value) for value in pattern.findall(text)))


# Fields a log line may carry: numbers, booleans and a few short identifiers; never content.
TEXT_FIELDS = frozenset({"event", "reason", "phase", "workload", "contender", "latency"})
LOG_FIELDS = TEXT_FIELDS | {
    "concurrency", "run", "attempt", "rps", "p50_ms", "p95_ms", "p99_ms", "ok", "errors", "shed",
    "http_429", "in_band", "rps_ratio", "p99_ratio", "won", "ratio_median", "ratio_min",
}  # fmt: skip
MAX_LINE_BYTES = 512


def lane_line(event: str, **fields: Any) -> str:
    """One JSON log line (NFR-3): known fields only, short strings, at most 512 bytes."""
    unknown = set(fields) - LOG_FIELDS
    if unknown:
        raise ValueError(f"unknown log field(s): {sorted(unknown)}")
    for name, value in fields.items():
        if isinstance(value, str) and (name not in TEXT_FIELDS or len(value) > 64):
            raise ValueError(f"string not allowed in field {name}")
    line = json.dumps({"event": event, **fields}, separators=(",", ":"))
    if len(line.encode()) > MAX_LINE_BYTES:
        raise ValueError(f"log line over {MAX_LINE_BYTES} bytes")
    return line


@dataclass(frozen=True)
class AaResult:
    rps_ratio: float
    p99_ratio: float
    in_band: bool


def aa_gate(
    a: Sequence[RunCell], b: Sequence[RunCell], log: Callable[[str], None] = LOG.info
) -> AaResult:
    """FR-14: an arm against itself must read inside [0.97, 1.03] (rps and p99), else void."""
    if len(a) != LANE_RUNS or len(b) != LANE_RUNS:
        raise ValueError(f"the A/A gate needs {LANE_RUNS} paired runs")
    rps = median([x.rps / y.rps for x, y in zip(a, b, strict=True)])
    tail = median([x.p99_ms / y.p99_ms for x, y in zip(a, b, strict=True)])
    result = AaResult(rps, tail, all(T_AA_LO <= v <= T_AA_HI for v in (rps, tail)))
    if not result.in_band:
        log(
            lane_line(
                "lane_void", reason="aa_gate", rps_ratio=round(rps, 4), p99_ratio=round(tail, 4)
            )
        )
    return result


def cell_seconds(rival_rps: Sequence[float], cap: int = T_CELL_MAX) -> tuple[int, bool]:
    """Seconds for a cell: at least 12 and enough for T_SAMPLES of the slowest contender.

    The bool is True when the cap forces p95 (the report labels the cell).
    """
    slowest = min(rival_rps)
    if slowest <= 0:
        return cap, True
    need = max(MIN_CELL_S, math.ceil(T_SAMPLES / slowest))
    return (cap, True) if need > cap else (need, False)


class LaneStopped(RuntimeError):
    """The lane cannot continue; `phase` and `exit_code` say where and how."""

    def __init__(self, message: str, phase: str, exit_code: int = EXIT_FAILED) -> None:
        super().__init__(message)
        self.phase, self.exit_code = phase, exit_code


def run_round[T](measure_round: Callable[[], T], log: Callable[[str], None] = LOG.info) -> T:
    """Run one round; a saturated generator or busy host voids it (nothing kept) and repeats.

    After MAX_VOIDS voids the lane stops with exit 1 in phase `measure` (F3).
    """
    for attempt in range(MAX_VOIDS):
        try:
            return measure_round()
        except GeneratorSaturated:
            log(lane_line("lane_void", reason="generator_saturated", attempt=attempt))
        except hostgate.HostBusy:
            log(lane_line("lane_void", reason="host_busy", attempt=attempt))
    raise LaneStopped(f"round voided {MAX_VOIDS} times", "measure")


def run_preflight(
    limits: hostgate.HostLimits,
    record: dict[str, Any] | None = None,
    log: Callable[[str], None] = LOG.info,
) -> int:
    """Exit code of the host check: 0 quiet, 2 (phase `preflight`) refused; starts nothing."""
    try:
        hostgate.check(limits, record)
    except hostgate.HostBusy:
        log(lane_line("lane_fail", phase="preflight", reason="host_busy"))
        return EXIT_REFUSED
    return 0


# ---- orchestration (needs live contenders; not unit-tested) -------------------------------


def shed_total(handle: Handle) -> int:
    connection = http.client.HTTPConnection("127.0.0.1", handle.port, timeout=5)
    try:
        connection.request("GET", "/metrics")
        return parse_shed_total(connection.getresponse().read().decode("utf-8", "replace"))
    finally:
        connection.close()


def measure_one(
    contender: Any, handle: Handle, workload: Workload, clients: int, seconds: int
) -> RunCell:
    """One cell for one contender; the engine also reports its shed delta."""
    # imported here: the harness's torch-side modules are absent from the enforcer test env
    from benchlib.measure import ContenderFailed, path_for
    from benchlib.workloads import request_for

    request = request_for(workload, 0)
    spec = LoadSpec(
        handle.base_url + path_for(contender, request.route),
        request.body,
        request.content_type,
        clients,
        warmup_s=2,
        measure_s=seconds,
        headers=dict(handle.headers),
        generator_threads=generator_threads_for(clients),
    )
    is_engine = contender.id.startswith("engine")
    before = shed_total(handle) if is_engine else 0
    result = run_load(spec)
    if handle.process.poll() is not None:
        raise ContenderFailed(f"{handle.name} exited during {workload.id} c={clients}")
    shed = shed_total(handle) - before if is_engine else 0
    return RunCell(
        result.rps, result.p50_ms, result.p95_ms, result.p99_ms, result.ok, result.errors, shed
    )


def collect_round(
    arms: Mapping[str, Any],
    tuned: Mapping[str, Config],
    workload: Workload,
    run: int,
    seconds: Mapping[int, int],
    golden: Any,
) -> dict[tuple[str, int], RunCell]:
    """One paired run: every arm in Latin-square order, a fresh process each, five concurrencies."""
    from benchlib.measure import parity_gate

    cells: dict[tuple[str, int], RunCell] = {}
    for name in latin_square(sorted(arms), run):
        with tempfile.TemporaryDirectory() as directory:
            handle = arms[name].start(Path(directory), tuned[name], [workload.model_id])
            try:
                gate = parity_gate(arms[name], handle, workload, golden)
                if gate.verdict != "pass":
                    raise LaneStopped(f"{name} {workload.id} refused: {gate.reason}", "parity")
                for clients in LANE_CONCURRENCIES:
                    cells[name, clients] = measure_one(
                        arms[name], handle, workload, clients, seconds[clients]
                    )
            finally:
                arms[name].stop(handle)
    return cells


def lane_workload(
    arms: Mapping[str, Any], tuned: Mapping[str, Config], workload: Workload, golden: Any
) -> dict[int, CellVerdict]:
    """Burn-in (sets the cell lengths), then 7 paired runs, then a verdict per concurrency."""
    burn = run_round(
        lambda: collect_round(
            arms, tuned, workload, 0, dict.fromkeys(LANE_CONCURRENCIES, MIN_CELL_S), golden
        )
    )
    seconds, p95 = {}, {}
    for clients in LANE_CONCURRENCIES:
        rivals = [c.rps for (name, k), c in burn.items() if k == clients and name != "engine"]
        seconds[clients], p95[clients] = cell_seconds(rivals)
    runs: dict[tuple[str, int], list[RunCell]] = {}
    for run in range(1, LANE_RUNS + 1):
        done = run_round(lambda r=run: collect_round(arms, tuned, workload, r, seconds, golden))
        for key, cell in done.items():
            runs.setdefault(key, []).append(cell)
        require_zero(done)
    cls = workload_class(workload.id)
    return {
        clients: lane_verdict(
            cls,
            runs["engine", clients],
            {n: runs[n, clients] for n in arms if n != "engine"},
            p95=p95[clients],
        )
        for clients in LANE_CONCURRENCIES
    }


def crosscheck_workload(engine: Any, tuned: Config, workload: Workload, golden: Any) -> None:
    """H11a: oha and the independent generator agree within T_XCHECK on ResNet-18 (median of 7)."""
    from benchlib.crosscheck import agree, independent_rps
    from benchlib.measure import parity_gate, path_for
    from benchlib.workloads import request_for

    request = request_for(workload, 0)
    with tempfile.TemporaryDirectory() as directory:
        handle = engine.start(Path(directory), tuned, [workload.model_id])
        try:
            if parity_gate(engine, handle, workload, golden).verdict != "pass":
                raise LaneStopped("engine refused by the parity gate", "parity")
            url = handle.base_url + path_for(engine, request.route)
            for clients in CROSSCHECK_CONCURRENCIES:
                spec = LoadSpec(url, request.body, request.content_type, clients, 2, MIN_CELL_S)
                spec = replace(spec, generator_threads=generator_threads_for(clients))
                oha = [run_load(spec).rps for _ in range(LANE_RUNS)]
                other = [
                    independent_rps(url, request.body, request.content_type, clients, MIN_CELL_S)
                    for _ in range(LANE_RUNS)
                ]
                if not agree(median(oha), median(other), log=LOG.error):
                    raise LaneStopped(f"generators disagree at c={clients}", "crosscheck")
        finally:
            engine.stop(handle)


def cmd_lane(args: argparse.Namespace) -> None:
    from benchlib import compete, tuning
    from benchlib.contenders.engine import Engine

    logging.basicConfig(level=logging.INFO, format="%(asctime)s %(name)s %(message)s")
    limits = hostgate.HostLimits.from_env()
    code = run_preflight(limits)
    if args.preflight or code:
        sys.exit(code)
    out = compete.report_dir(args.report)
    tuned = tuning.load(out / "tuned.json")
    arms = {"engine": Engine(extra_env=LANE_ENGINE_ENV)} | {
        rival: compete.FACTORIES[rival]() for rival in compete.RIVALS
    }
    results: dict[str, Any] = {}
    try:
        if args.crosscheck:
            (resnet,) = compete.select_workloads(["w2-classify-resnet18"])
            crosscheck_workload(arms["engine"], tuned["engine"][resnet.id], resnet, compete.golden)
            return
        for workload in compete.select_workloads(args.workloads):
            by_id = {name: tuned[name][workload.id] for name in arms}
            verdicts = lane_workload(arms, by_id, workload, compete.golden)
            results[workload.id] = {str(k): v.__dict__ for k, v in verdicts.items()}
    except LaneStopped as stopped:
        LOG.error(lane_line("lane_fail", phase=stopped.phase))
        sys.exit(stopped.exit_code)
    (out / "lane_results.json").write_text(json.dumps(results, indent=2), encoding="utf-8")
    compete.emit(f"wrote {out / 'lane_results.json'}")


def add_parser(sub: Any) -> None:
    lane = sub.add_parser("lane", help="1/2/8/32/128-client lane with class verdicts")
    lane.add_argument("--preflight", action="store_true", help="check the host and stop")
    lane.add_argument("--crosscheck", action="store_true", help="oha vs independent generator")
    lane.add_argument("--workloads", nargs="+", help="workload ids (default: all)")
    lane.set_defaults(fn=cmd_lane)
