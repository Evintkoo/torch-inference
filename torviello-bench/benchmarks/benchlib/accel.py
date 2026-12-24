# Copyright (c) 2026 Torviello.
"""ResNet-18 on the Neural Engine against today's engine and the rivals (ticket 0087).

LOCAL-ONLY by the owner's decision of 2026-12-23. These rows never enter the CPU campaign:
the arms live here, not in `compete.FACTORIES`, and no CPU verdict reads this file.
"""

from __future__ import annotations

import argparse
import json
import os
import random
import tempfile
import time
from collections.abc import Callable
from pathlib import Path
from statistics import median
from typing import Any

from benchlib import hostgate
from benchlib.contenders.base import Config
from benchlib.contenders.engine import Engine
from benchlib.contenders.fastapi_server import FastApiServer
from benchlib.contenders.litserve_server import LitServe
from benchlib.loadgen import LoadSpec, run_load
from benchlib.workloads import BY_ID, request_for

WORKLOAD = BY_ID["w2-classify-resnet18"]
LABEL = "LOCAL-ONLY, Apple silicon, CoreML with the Neural Engine requested, fp16"
NEW, OLD = "engine-coreml", "engine-old"
GATE = hostgate.HostLimits(max_load1=20.0, max_cpu_busy_pct=60.0, allow_battery=True)


def arms(new: Path, old: Path) -> dict[str, Callable[[], tuple[Any, Config]]]:
    return {
        NEW: lambda: (Engine(binary=new, variant="coreml"), Config(2, 1)),
        OLD: lambda: (Engine(binary=old), Config(2, 2, adaptive=True)),
        "fastapi-torch": lambda: (FastApiServer("torch"), Config(2, 1)),
        "litserve": lambda: (LitServe(), Config(2, 1)),
        "fastapi-ort-coreml": lambda: (FastApiServer("ort-coreml"), Config(2, 1)),
    }


def summarise(rows: list[dict[str, Any]]) -> dict[str, Any]:
    """Median rps per arm and client count, and the new engine's ratio to each other arm.

    `separated` is the only basis for "faster": every new run beat every run of that arm.
    """
    cells: dict[int, dict[str, list[float]]] = {}
    for row in rows:
        cells.setdefault(row["clients"], {}).setdefault(row["arm"], []).append(row["rps"])
    out: dict[str, Any] = {}
    for clients, by_arm in sorted(cells.items()):
        new = by_arm.get(NEW, [])
        out[str(clients)] = {
            arm: {
                "runs": len(runs),
                "rps_median": round(median(runs), 1),
                "ratio": round(median(new) / median(runs), 2) if new else None,
                "separated": bool(new) and arm != NEW and min(new) > max(runs),
            }
            for arm, runs in by_arm.items()
        }
    return out


def quiet(wait_s: float) -> dict[str, Any]:
    end = time.monotonic() + wait_s
    while True:
        try:
            return hostgate.check(GATE)
        except hostgate.HostBusy:
            if time.monotonic() > end:
                raise
            time.sleep(5)


def measure(contender: Any, config: Config, seconds: float, wait_s: float) -> list[dict[str, Any]]:
    rows = []
    with tempfile.TemporaryDirectory() as directory:
        handle = contender.start(Path(directory), config, [WORKLOAD.model_id])
        try:
            request = request_for(WORKLOAD, 0)
            path = getattr(contender, "path_for", lambda route: route)(request.route)

            def load(clients: int, duration: float) -> Any:
                return run_load(
                    LoadSpec(
                        handle.base_url + path, request.body, request.content_type,
                        clients, 0, duration, headers=dict(handle.headers),
                    )
                )  # fmt: skip

            load(2, 1.5)
            for clients in (1, 2):
                host = quiet(wait_s)
                result = load(clients, seconds)
                rows.append(
                    {
                        "clients": clients, "rps": round(result.rps, 1),
                        "p50_ms": round(result.p50_ms, 3), "p99_ms": round(result.p99_ms, 3),
                        "errors": result.errors, "load1": host["load1"],
                        "busy": host["cpu_busy_pct"], "power": host["power"],
                        "load1_after": round(os.getloadavg()[0], 1),
                    }
                )  # fmt: skip
        finally:
            contender.stop(handle)
    return rows


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--new", type=Path, required=True)
    parser.add_argument("--old", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--seconds", type=float, default=4.0)
    parser.add_argument("--wait", type=float, default=1800.0)
    parser.add_argument("--only", nargs="+")
    args = parser.parse_args()
    chosen = arms(args.new, args.old)
    names = args.only or list(chosen)
    rng = random.Random(87)  # noqa: S311 (run order, not a secret)
    rows: list[dict[str, Any]] = []
    args.out.parent.mkdir(parents=True, exist_ok=True)
    for index in range(args.rounds):
        rng.shuffle(names)
        for name in names:
            contender, config = chosen[name]()
            for row in measure(contender, config, args.seconds, args.wait):
                rows.append({"round": index, "arm": name, **row})
            report = {"label": LABEL, "rows": rows, "summary": summarise(rows)}
            args.out.write_text(json.dumps(report, indent=1), encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
