# Copyright (c) 2026 Torviello.
"""A/A band and before/after verdicts for the per-process evaluation (plan 2026-12-15, NFR-1, H9).

  python -m benchlib.process_eval.compare band <baseline-a> <baseline-b> <band.json>
  python -m benchlib.process_eval.compare verdict <band.json> <after-a> [<after-b>] <verdict.json>
  python -m benchlib.process_eval.compare interleaved <out.json> --old <run>... --new <run>...
  python -m benchlib.process_eval.compare typical <run>...

The band is frozen once from two baseline runs: per row and metric, max(5%, 2 x |a - b| / mean(a, b)).
A row regresses when the after value (mean of the after runs) exceeds the baseline mean by more than its band.

`interleaved` compares old and new binaries run alternately on the same host, so slow drift in background load
hits both. A row is `faster` or `slower` only when every new run is beyond every old run (otherwise `overlap`,
no claim); it regresses when it is `slower` and the median ratio exceeds 1 + FLOOR.

`typical` prints the run to present in a report: the one with the smallest median |log(value / median of the
runs)| over every row and metric present in all runs.
"""

from __future__ import annotations

import json
import math
import sys
from pathlib import Path
from typing import Any

from benchlib.process_eval.console import emit

METRICS = ("wall_ms_p50", "cpu_ms_per_op")
FLOOR = 0.05


def rows(path: Path) -> dict[str, dict[str, Any]]:
    data = json.loads((path / "results.json").read_text())
    return {row["process_id"]: row for row in data["processes"]}


def _mean(values: list[float]) -> float:
    return sum(values) / len(values)


def band(a: dict[str, dict[str, Any]], b: dict[str, dict[str, Any]]) -> dict[str, dict[str, Any]]:
    """Per row: baseline mean and frozen relative band for each metric. Rows absent from either run are skipped."""
    out: dict[str, dict[str, Any]] = {}
    for pid in sorted(set(a) & set(b)):
        entry: dict[str, Any] = {"name": a[pid]["name"]}
        for metric in METRICS:
            x, y = float(a[pid][metric]), float(b[pid][metric])
            mean = (x + y) / 2
            spread = abs(x - y) / mean if mean > 0 else 0.0
            entry[metric] = {"a": x, "b": y, "mean": mean, "band": max(FLOOR, 2 * spread)}
        out[pid] = entry
    return out


def verdict(
    frozen: dict[str, dict[str, Any]], after: list[dict[str, dict[str, Any]]]
) -> list[dict[str, Any]]:
    """One record per row and metric: baseline mean, after mean, ratio, band, and whether it regressed."""
    out = []
    for pid, entry in frozen.items():
        present = [run[pid] for run in after if pid in run]
        for metric in METRICS:
            base = entry[metric]["mean"]
            if not present:
                out.append({"process_id": pid, "name": entry["name"], "metric": metric, "baseline": base,
                            "after": None, "ratio": None, "band": entry[metric]["band"], "regressed": True,
                            "note": "row missing after the change"})  # fmt: skip
                continue
            value = _mean([float(row[metric]) for row in present])
            ratio = value / base if base > 0 else 1.0
            out.append({"process_id": pid, "name": entry["name"], "metric": metric, "baseline": base,
                        "after": value, "ratio": ratio, "band": entry[metric]["band"],
                        "regressed": ratio > 1 + entry[metric]["band"], "note": ""})  # fmt: skip
    return out


def _median(values: list[float]) -> float:
    ordered = sorted(values)
    middle = len(ordered) // 2
    return ordered[middle] if len(ordered) % 2 else (ordered[middle - 1] + ordered[middle]) / 2


def interleaved(
    old: list[dict[str, dict[str, Any]]], new: list[dict[str, dict[str, Any]]]
) -> list[dict[str, Any]]:
    """One record per row and metric present in every run: medians, ratio new/old, outcome and regression."""
    common = set.intersection(*(set(run) for run in old + new))
    out = []
    for pid in sorted(common):
        for metric in METRICS:
            before = [float(run[pid][metric]) for run in old]
            after = [float(run[pid][metric]) for run in new]
            old_median, new_median = _median(before), _median(after)
            ratio = new_median / old_median if old_median > 0 else 1.0
            if max(after) < min(before):
                outcome = "faster"
            elif min(after) > max(before):
                outcome = "slower"
            else:
                outcome = "overlap"
            out.append({"process_id": pid, "name": old[0][pid]["name"], "metric": metric, "old": before,
                        "new": after, "old_median": old_median, "new_median": new_median, "ratio": ratio,
                        "outcome": outcome, "regressed": outcome == "slower" and ratio > 1 + FLOOR})  # fmt: skip
    return out


def typical(runs: list[dict[str, dict[str, Any]]]) -> int:
    """Index of the run nearest the per-row median of all runs."""
    common = set.intersection(*(set(run) for run in runs))
    distances: list[list[float]] = [[] for _ in runs]
    for pid in common:
        for metric in METRICS:
            values = [float(run[pid][metric]) for run in runs]
            middle = _median(values)
            if middle <= 0 or min(values) <= 0:
                continue
            for index, value in enumerate(values):
                distances[index].append(abs(math.log(value / middle)))
    scores = [_median(d) if d else math.inf for d in distances]
    return scores.index(min(scores))


def main(argv: list[str] | None = None) -> int:
    args = sys.argv[1:] if argv is None else argv
    if args[:1] == ["band"] and len(args) == 4:
        frozen = band(rows(Path(args[1])), rows(Path(args[2])))
        Path(args[3]).write_text(json.dumps(frozen, indent=2))
        return 0
    if args[:1] == ["verdict"] and len(args) in (4, 5):
        frozen = json.loads(Path(args[1]).read_text())
        result = verdict(frozen, [rows(Path(p)) for p in args[2:-1]])
        Path(args[-1]).write_text(json.dumps(result, indent=2))
        bad = [r for r in result if r["regressed"]]
        for r in bad:
            emit(
                f"regressed {r['process_id']} {r['metric']}: ratio {r['ratio']} > 1 + {r['band']:.3f}"
            )
        return 1 if bad else 0
    if args[:1] == ["interleaved"] and "--old" in args and "--new" in args:
        old_at, new_at = args.index("--old"), args.index("--new")
        old_paths, new_paths = args[old_at + 1 : new_at], args[new_at + 1 :]
        if args[1:old_at] and old_paths and new_paths:
            result = interleaved(
                [rows(Path(p)) for p in old_paths], [rows(Path(p)) for p in new_paths]
            )
            Path(args[1]).write_text(json.dumps(result, indent=2))
            bad = [r for r in result if r["regressed"]]
            for r in bad:
                emit(
                    f"regressed {r['process_id']} {r['metric']}: median ratio {r['ratio']:.3f}, every run slower"
                )
            return 1 if bad else 0
    if args[:1] == ["typical"] and len(args) >= 2:
        emit(args[1 + typical([rows(Path(p)) for p in args[1:]])])
        return 0
    emit(__doc__)
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
