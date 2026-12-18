# Copyright (c) 2026 Torviello.
"""Paired request-level comparison of two live engines (iteration 3).

Both engines run at once. Each request goes to both, back to back, in a random order (one request in flight), and
the per-pair ratio b/a is analysed, so host drift hits both sides of a pair equally. A byte-identical copy as `--b` is
the A/A control. The host gate is the harness's own and is never raised.
"""

from __future__ import annotations

import argparse
import json
import random
import shutil
import tempfile
import time
from pathlib import Path
from typing import Any

import numpy as np

from benchlib.process_eval import run as R
from benchlib.process_eval.console import emit

DEFAULT_ROWS = "E50,E51,E52,E60,E61,E63"
PAIRS = 2000  # T_PAIRS
BOOT = 10_000  # T_BOOT
SEED = 7


def pair_orders(n: int, seed: int = SEED) -> list[bool]:
    """True means a goes first. Half and half, shuffled, so the position effect cancels."""
    orders = [True] * (n // 2) + [False] * (n - n // 2)
    random.Random(seed).shuffle(orders)  # noqa: S311  a fair order, not a secret
    return orders


def paired_ratio(a: list[float], b: list[float], seed: int = SEED) -> tuple[float, float, float]:
    """Median of the per-pair ratio b/a with a bootstrap 95% interval."""
    ratios = np.asarray(b, dtype=float) / np.asarray(a, dtype=float)
    rng = np.random.default_rng(seed)
    picks = rng.integers(0, len(ratios), size=(BOOT, len(ratios)))
    medians = np.median(ratios[picks], axis=1)
    return (
        float(np.median(ratios)),
        float(np.percentile(medians, 2.5)),
        float(np.percentile(medians, 97.5)),
    )


def mark(blocks: list[tuple[float, float, float]]) -> str:
    """SLOWER / faster only when the interval excludes 1 on the same side in every block."""
    if all(lo > 1 for _, lo, _ in blocks):
        return "SLOWER"
    if all(hi < 1 for _, _, hi in blocks):
        return "faster"
    return "overlap"


def cpu_s(engine: R.Engine) -> float:
    times = engine.ps.cpu_times()
    return times.user + times.system


def measure(
    engines: tuple[R.Engine, R.Engine], case: R.Case, pairs: int, warmup: int, seed: int
) -> dict[str, Any]:
    clients = (R.Http(engines[0].port), R.Http(engines[1].port))
    for _ in range(warmup):
        for engine, client in zip(engines, clients, strict=True):
            R.run_case_once(engine, client, case)
    walls: tuple[list[float], list[float]] = ([], [])
    cpu0 = (cpu_s(engines[0]), cpu_s(engines[1]))
    for a_first in pair_orders(pairs, seed):
        for side in (0, 1) if a_first else (1, 0):
            started = time.perf_counter()
            R.run_case_once(engines[side], clients[side], case)
            walls[side].append((time.perf_counter() - started) * 1000)
    ratio, lo, hi = paired_ratio(walls[0], walls[1])
    cpu = [(cpu_s(engines[i]) - cpu0[i]) * 1000 / pairs for i in (0, 1)]
    return {"row": case.pid, "pairs": pairs, "median_ratio": ratio, "ci_lo": lo, "ci_hi": hi,
            "a_wall_ms_p50": float(np.median(walls[0])), "b_wall_ms_p50": float(np.median(walls[1])),
            "a_cpu_ms_per_op": cpu[0], "b_cpu_ms_per_op": cpu[1], "a_walls": walls[0], "b_walls": walls[1]}  # fmt: skip


def parse_env(items: list[str]) -> dict[str, str]:
    return dict(item.split("=", 1) for item in items)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--a", type=Path, required=True, help="the reference binary")
    parser.add_argument("--b", type=Path, required=True, help="the binary compared against --a")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--rows", default=DEFAULT_ROWS)
    parser.add_argument("--pairs", type=int, default=PAIRS)
    parser.add_argument("--blocks", type=int, default=2)
    parser.add_argument("--warmup", type=int, default=50)
    parser.add_argument(
        "--b-env",
        action="append",
        default=[],
        help="KEY=VALUE for engine b only (positive control)",
    )
    parser.add_argument(
        "--libtorch-lib", default=str(Path.home() / ".cache/torviello/libtorch/torch/lib")
    )
    R.add_gate_args(parser)
    args = parser.parse_args(argv)
    start = R.gate(args)
    if start is None:
        return 3
    args.out.mkdir(parents=True, exist_ok=True)
    wanted = set(args.rows.split(","))
    root = Path(tempfile.mkdtemp(prefix="paired-"))
    engines = (R.start_engine(args.a.resolve(), root / "a", args.libtorch_lib, {}),
               R.start_engine(args.b.resolve(), root / "b", args.libtorch_lib, parse_env(args.b_env)))  # fmt: skip
    blocks: dict[str, list[dict[str, Any]]] = {}
    try:
        for engine in engines:
            client = R.Http(engine.port)
            for model in R.ALL_MODELS:
                client.call("POST", f"/models/{model}/load", headers=engine.headers)
        for block in range(args.blocks):
            for case in (c for c in R.cases(args.pairs) if c.pid in wanted):
                before = R.gate(args)
                if before is None:
                    raise SystemExit(3)
                row = measure(engines, case, args.pairs, args.warmup, SEED + block)
                row["block"], row["gate_before"] = block, before
                blocks.setdefault(case.pid, []).append(row)
                emit(f"{case.pid} block {block} pairs {args.pairs} ratio {row['median_ratio']:.3f} "
                      f"[{row['ci_lo']:.3f}, {row['ci_hi']:.3f}]", flush=True)  # fmt: skip
    finally:
        for engine in engines:
            R.terminate(engine.process)
        shutil.rmtree(root, ignore_errors=True)
    verdicts = {
        pid: mark([(r["median_ratio"], r["ci_lo"], r["ci_hi"]) for r in rows])
        for pid, rows in blocks.items()
    }
    (args.out / "paired.json").write_text(json.dumps(
        {"meta": {"a": str(args.a), "b": str(args.b), "b_env": args.b_env, "pairs": args.pairs, "blocks": args.blocks,
                  "host_gate_start": start, "host_gate_end": R.gate(args)},
         "verdicts": verdicts, "rows": blocks}))  # fmt: skip
    emit(json.dumps(verdicts), flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
