# Copyright (c) 2026 Torviello.
"""Give every contender its best configuration under the same compute budget (FR2, H6)."""

from __future__ import annotations

import json
import logging
import tempfile
from pathlib import Path
from statistics import median

from benchlib import hostgate
from benchlib.contenders.base import BUDGET_CORES, Config
from benchlib.hostgate import HostBusy
from benchlib.measure import ContenderFailed, measure_cell
from benchlib.workloads import Workload

LOG = logging.getLogger(__name__)

GRID = [Config(1, 2), Config(2, 1)]
DEFAULT = Config(1, 1)  # what an untuned install does: one worker, one thread
TUNE_CONCURRENCIES = (1, BUDGET_CORES)  # the concurrencies the campaign measures
TUNE_ROUNDS = 3  # interleaved passes over the grid; the median of them is the score
T_SPREAD = (
    0.15  # a config whose rounds differ by more than this fraction was measured on a noisy host
)
TUNE_WARMUP_S = 1
TUNE_MEASURE_S = 4


def grid_within_budget(contender: object = None) -> list[Config]:
    grid = [*GRID, *getattr(contender, "extra_grid", ())]
    return [config for config in grid if config.within_budget(BUDGET_CORES)]


def score(rounds: list[dict[int, float]]) -> float:
    """Median over rounds of each concurrency's throughput, summed over concurrencies."""
    return sum(median(r[c] for r in rounds) for c in rounds[0])


def spread(rounds: list[dict[int, float]]) -> float:
    """(max - min) / median of the per-round totals."""
    totals = [sum(r.values()) for r in rounds]
    return (max(totals) - min(totals)) / median(totals)


def require_stable(config: Config, rounds: list[dict[int, float]]) -> None:
    if spread(rounds) > T_SPREAD:
        totals = [round(sum(r.values()), 1) for r in rounds]
        label = f"{config.workers}x{config.threads}{'a' if config.adaptive else ''}"
        raise HostBusy(
            f"tuning unstable for {label}: "
            f"spread {spread(rounds):.2f} > {T_SPREAD}, round totals {totals}"
        )


def choose(per_config: dict[Config, list[dict[int, float]]]) -> Config:
    """Highest score wins; ties go to the smaller worker count (cheaper to run)."""
    return max(
        per_config,
        key=lambda c: (score(per_config[c]), -c.workers, -c.threads),
    )


def sweep(contender: object, workload: Workload, models: list[str]) -> dict[str, object]:
    """Measure every grid point and the untuned default, in interleaved rounds."""
    configs = [DEFAULT, *grid_within_budget(contender)]
    per_config: dict[Config, list[dict[int, float]]] = {c: [] for c in configs}
    for round_index in range(TUNE_ROUNDS):
        for config in configs:
            hostgate.check(hostgate.HostLimits.from_env())
            with tempfile.TemporaryDirectory() as directory:
                handle = contender.start(Path(directory), config, models)
                try:
                    rows = {}
                    for concurrency in TUNE_CONCURRENCIES:
                        try:
                            row = measure_cell(
                                contender,
                                handle,
                                workload,
                                concurrency,
                                TUNE_WARMUP_S,
                                TUNE_MEASURE_S,
                            )
                            rows[concurrency] = row["rps"]
                        except ContenderFailed:
                            rows[concurrency] = 0.0
                finally:
                    contender.stop(handle)
            per_config[config].append(rows)
            LOG.info(
                "tune_round_done %s %dx%d round=%d %s",
                workload.id,
                config.workers,
                config.threads,
                round_index,
                rows,
            )
    best = choose({c: per_config[c] for c in grid_within_budget(contender)})
    try:
        require_stable(best, per_config[best])
    except HostBusy as unstable:
        raise HostBusy(f"{workload.id}: {unstable}") from None
    return {
        "workers": best.workers,
        "threads": best.threads,
        "adaptive": best.adaptive,
        "rps": round(score(per_config[best]), 1),
        "default_rps": round(score(per_config[DEFAULT]), 1),
        "spread": round(spread(per_config[best]), 3),
        "tried": {
            f"{c.workers}x{c.threads}{'a' if c.adaptive else ''}": round(score(v), 1)
            for c, v in per_config.items()
        },
    }


def load_partial(path: Path) -> dict[str, dict[str, dict[str, object]]]:
    """Workloads already tuned in an interrupted run, so a busy host never restarts them."""
    return json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}


def freeze(path: Path, tuned: dict[str, dict[str, dict[str, object]]]) -> None:
    """Write the configs once; the campaign refuses to run if the file is edited later."""
    path.write_text(json.dumps(tuned, indent=2, sort_keys=True), encoding="utf-8")


def load(path: Path) -> dict[str, dict[str, Config]]:
    raw = json.loads(path.read_text(encoding="utf-8"))
    return {
        contender: {
            workload: Config(
                int(entry["workers"]), int(entry["threads"]), bool(entry.get("adaptive", False))
            )
            for workload, entry in per_workload.items()
        }
        for contender, per_workload in raw.items()
    }
