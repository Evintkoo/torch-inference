# Copyright (c) 2026 Torviello.
"""The lane's decisions: frozen durations, the A/A block, the control and slowed arms (FR-13/14).

Pure functions, or functions that take injected callables; `lane_live` starts the real processes.
"""

from __future__ import annotations

import logging
from collections.abc import Callable, Mapping, Sequence
from pathlib import Path
from typing import Any

from benchlib import frozen
from benchlib.crosscheck import ArmConfig, calibrate_graded
from benchlib.lane import (
    EXIT_FAILED,
    LANE_CONCURRENCIES,
    LANE_RUNS,
    MAX_VOIDS,
    MIN_CELL_S,
    AaResult,
    CellVerdict,
    LaneStopped,
    RunCell,
    aa_gate,
    cell_seconds,
    lane_line,
    run_round,
    workload_class,
)
from benchlib.stats import median

LOG = logging.getLogger(__name__)
Plan = dict[int, tuple[int, bool]]  # clients -> (seconds, p95)

AA_CLIENTS = 8  # H12: the A/A gate per workload sits at c=8
CONTROL_CLIENTS = (2, 8, 32)  # T-LANE-10
T_SLOW_GROSS = 0.80
# name -> (engine environment, the one concurrency it is judged at): F1 at c=8, F14 at c=2.
SLOWED_ARMS: Mapping[str, tuple[Mapping[str, str], int]] = {
    "gross": ({"TORCH_INFERENCE_PERMITS": "1", "TORCH_INTRA_THREADS": "1"}, 8),
    "graded": ({}, 2),  # the environment is the one frozen by --calibrate-graded
}
SLOWER_ENV = {"TORCH_INTRA_THREADS": "1"}  # F15: one arm of the A/A control
GRADED_PERMITS, GRADED_INTRA = (1, 2, 3, 4), (1, 2, 3)  # the Task 3 grid (config-only slowdowns)


# ---- frozen cell durations (FR-13) --------------------------------------------------------


def cell_key(workload_id: str, clients: int) -> str:
    return f"{workload_id.split('-')[0]}/{clients}"


def durations_for(
    burn: Mapping[tuple[str, int], RunCell],
    concurrencies: Sequence[int],
    names: Sequence[str],
    workload_id: str,
) -> Plan:
    """Seconds per cell from the slowest of `names` in a burn-in round; the cap is per kind."""
    real = workload_id.split("-")[0] in frozen.REAL_WORKLOADS
    cap = frozen.T_CELL_MAX_REAL if real else frozen.T_CELL_MAX
    floor = frozen.MIN_CELL_REAL_S if real else MIN_CELL_S
    return {
        clients: cell_seconds(
            [c.rps for (name, k), c in burn.items() if k == clients and name in names], cap, floor
        )
        for clients in concurrencies
    }


def freeze_values(plans: Mapping[str, Plan]) -> dict[str, Any]:
    """The `frozen.json` content for these workloads' durations; p95 cells are listed."""
    seconds = {cell_key(w, k): s for w, plan in plans.items() for k, (s, _) in plan.items()}
    p95 = [cell_key(w, k) for w, plan in plans.items() for k, (_, flag) in plan.items() if flag]
    return {"cell_seconds": seconds, "p95_cells": sorted(p95)}


def load_sources(paths: Sequence[Path]) -> list[dict[str, Any]]:
    """Hash- and ceiling-checked `frozen.json` files; an edited or absent one stops it (F13)."""
    try:
        return [frozen.check_frozen(path) for path in paths]
    except (ValueError, OSError) as error:
        raise LaneStopped(f"frozen values refused: {error}", "freeze") from None


def frozen_plan(workload_id: str, sources: Sequence[Mapping[str, Any]]) -> Plan | None:
    """The frozen durations of one workload, None if it was never frozen, stop if only partly."""
    seconds = {k: v for s in sources for k, v in s.get("cell_seconds", {}).items()}
    p95 = {k for s in sources for k in s.get("p95_cells", [])}
    keys = {k: cell_key(workload_id, k) for k in LANE_CONCURRENCIES}
    found = [k for k, key in keys.items() if key in seconds]
    if not found:
        return None
    if len(found) != len(LANE_CONCURRENCIES):
        raise LaneStopped(f"{workload_id}: frozen durations cover only c={found}", "freeze")
    return {k: (int(seconds[key]), key in p95) for k, key in keys.items()}


def missing_workloads(ids: Sequence[str], sources: Sequence[Mapping[str, Any]]) -> list[str]:
    return [w for w in ids if frozen_plan(w, sources) is None]


def graded_env(sources: Sequence[Mapping[str, Any]]) -> dict[str, str]:
    """The environment of the graded arm frozen by `--calibrate-graded`."""
    for source in sources:
        if "graded_arm" in source:
            return dict(source["graded_arm"]["env"])
    raise LaneStopped("no graded arm is frozen: run --calibrate-graded first", "freeze")


# ---- the A/A gate, the control and the slowed arms (FR-14, H11) ---------------------------


def aa_block(
    measure_round: Callable[[int], Mapping[tuple[str, int], RunCell]],
    workload_id: str,
    concurrencies: Sequence[int],
    log: Callable[[str], None] = LOG.info,
) -> dict[int, AaResult]:
    """7 paired runs of `engine` against `engine-b`; one `lane_aa` line per cell."""
    rounds = [run_round(lambda r=run: measure_round(r), log) for run in range(1, LANE_RUNS + 1)]
    results = {}
    for clients in concurrencies:
        result = aa_gate(
            [r["engine", clients] for r in rounds], [r["engine-b", clients] for r in rounds], log
        )
        log(
            lane_line(
                "lane_aa",
                workload=workload_id,
                clients=clients,
                ratio_rps=round(result.rps_ratio, 4),
                ratio_p99=round(result.p99_ratio, 4),
                in_band=result.in_band,
            )
        )
        results[clients] = result
    return results


def run_aa_gate(
    measure_round: Callable[[int], Mapping[tuple[str, int], RunCell]],
    workload_id: str,
    clients: int,
    log: Callable[[str], None] = LOG.info,
) -> None:
    """FR-14: an out-of-band block is void and repeated; it is never waived (F15, phase aa_gate)."""
    for _ in range(MAX_VOIDS):
        if aa_block(measure_round, workload_id, (clients,), log)[clients].in_band:
            return
    raise LaneStopped(f"{workload_id} c={clients}: A/A out of band {MAX_VOIDS} times", "aa_gate")


def control_check(results: Mapping[int, AaResult], *, expect_in_band: bool) -> list[str]:
    """T-LANE-10: engine vs engine reads in band; with one arm slowed it must not (F15)."""
    found = []
    for clients, result in sorted(results.items()):
        if result.in_band and not expect_in_band:
            found.append(f"c={clients} is inside the band although one arm is slowed")
        elif not result.in_band and expect_in_band:
            rps, tail = result.rps_ratio, result.p99_ratio
            found.append(f"c={clients} is out of band (rps {rps:.3f}, p99 {tail:.3f})")
    return found


def slowed_check(kind: str, verdict: CellVerdict) -> list[str]:
    """T-LANE-06: a slowed engine is a loss; the gross arm is also at most T_SLOW_GROSS."""
    if verdict.won:
        return ["reported won"]
    if kind == "gross" and verdict.ratio_median > T_SLOW_GROSS:
        return [f"ratio {verdict.ratio_median:.3f} is above T_SLOW_GROSS {T_SLOW_GROSS:.2f}"]
    return []


def graded_grid() -> list[dict[str, str]]:
    return [
        {"TORCH_INFERENCE_PERMITS": str(p), "TORCH_INTRA_THREADS": str(t)}
        for p in GRADED_PERMITS
        for t in GRADED_INTRA
    ]


def calibrate(
    measure: Callable[[Mapping[str, str]], Sequence[RunCell]],
    tuned: Sequence[RunCell],
    r_tuned: float,
) -> ArmConfig:
    """Measure every grid point at w2 c=2 and pick the 1.15x one (raises if none lands)."""
    grid = [ArmConfig(env, measure(env)) for env in graded_grid()]
    return calibrate_graded(tuned, grid, r_tuned)


def graded_record(arm: ArmConfig, tuned: Sequence[RunCell], r_tuned: float) -> dict[str, Any]:
    slowdown = median([c.rps for c in tuned]) / median([c.rps for c in arm.measured])
    return {
        "graded_arm": {"env": dict(arm.env), "slowdown": round(slowdown, 4), "r_tuned": r_tuned}
    }


# ---- selection, log lines and the exit code ----------------------------------------------


def resolve_workloads(tokens: Sequence[str] | None, ids: Sequence[str]) -> list[str]:
    """Ids, id prefixes (`w7`) and comma lists (`w7,w8,w9`, as the operator section writes)."""
    if not tokens:
        return list(ids)
    wanted = [t for token in tokens for t in token.split(",") if t]
    unknown = [t for t in wanted if not any(i == t or i.split("-")[0] == t for i in ids)]
    if unknown:
        raise ValueError(f"unknown workload(s): {', '.join(unknown)}")
    return [i for i in ids if i in wanted or i.split("-")[0] in wanted]


def cell_line(workload_id: str, name: str, clients: int, run: int, row: RunCell) -> str:
    return lane_line(
        "lane_cell",
        workload=workload_id,
        contender=name,
        clients=clients,
        run=run,
        rps=round(row.rps, 2),
        p99_ms=round(row.p99_ms, 2),
        samples=row.ok,
        ok=row.ok,
        errors=row.errors,
        shed=row.shed,
        **{"class": workload_class(workload_id)},
    )


def verdict_line(workload_id: str, clients: int, v: CellVerdict) -> str:
    return lane_line(
        "lane_verdict",
        workload=workload_id,
        clients=clients,
        ratio_median=round(v.ratio_median, 4),
        ratio_min=round(v.ratio_min, 4),
        p99_ratio_median=round(v.p99_ratio_median, 4),
        spread=round(v.engine_spread, 4),
        won=v.won,
        **{"class": v.cls},
    )


def exit_code(results: Mapping[str, Mapping[int, CellVerdict]]) -> int:
    """0 when every verdict cell is won (an informational baseline has none); else 1."""
    cells = [v for per in results.values() for v in per.values() if not v.informational]
    return 0 if all(v.won for v in cells) else EXIT_FAILED
