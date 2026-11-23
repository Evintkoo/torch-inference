# Copyright (c) 2026 Torviello.
"""Median and spread over repeated runs (ticket 0003, FR4).

A report is built from at least ``T_RUNS`` runs of one revision on one device.
Runs from different revisions or devices, failed runs, and dirty trees are
refused. Exit status: 0 written, 1 refused.
"""

from __future__ import annotations

import argparse
import json
import statistics
import sys
from pathlib import Path
from typing import Any

# Frozen: the report is the median of at least three runs.
T_RUNS = 3


class TooFewRunsError(ValueError):
    """Fewer than T_RUNS runs."""


class MixedRunsError(ValueError):
    """Runs that cannot be pooled into one report."""


def _value(run: dict[str, Any], path: tuple[str, ...]) -> float | None:
    value: Any = run
    for key in path:
        if not isinstance(value, dict) or key not in value:
            return None
        value = value[key]
    return value if isinstance(value, int | float) else None


def aggregate(runs: list[dict[str, Any]]) -> dict[str, Any]:
    from benchlib.budget import METRIC_PATHS  # noqa: PLC0415

    if len(runs) < T_RUNS:
        raise TooFewRunsError(f"need at least {T_RUNS} runs, got {len(runs)}")
    if len({(run["revision"]["commit"], run["device"]) for run in runs}) != 1:
        raise MixedRunsError("runs differ in revision or device")
    if not all(run.get("passed", False) for run in runs):
        raise MixedRunsError("a failed run cannot enter a report")
    if any(run["revision"].get("dirty") for run in runs):
        raise MixedRunsError("a dirty tree cannot enter a report")
    metrics: dict[str, Any] = {}
    for name, path in METRIC_PATHS.items():
        values = [_value(run, path) for run in runs]
        if any(value is None for value in values):
            continue
        median = statistics.median(values)
        spread = (max(values) - min(values)) / median * 100 if median else 0.0
        metrics[name] = {
            "median": median,
            "min": min(values),
            "max": max(values),
            "spread_percent": spread,
            "values": values,
        }
    return {
        "schema_version": 1,
        "runs": len(runs),
        "device": runs[0]["device"],
        "revision": runs[0]["revision"]["commit"],
        "metrics": metrics,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("runs", nargs="+", type=Path)
    args = parser.parse_args(argv)
    try:
        report = aggregate([json.loads(path.read_text(encoding="utf-8")) for path in args.runs])
    except (TooFewRunsError, MixedRunsError) as error:
        sys.stderr.write(f"report refused: {error}\n")
        return 1
    args.output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    # Run as a script, the package root is not on sys.path yet.
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    raise SystemExit(main())
