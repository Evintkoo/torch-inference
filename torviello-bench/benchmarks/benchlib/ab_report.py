# Copyright (c) 2026 Torviello.
"""Compare two arms of the classify benchmark that ran on the same runner (ticket 0061).

Each arm is a list of ``classify_bench.py`` result files. The arms alternate in
one job (A, B, A, B, ...), so they share the machine and the minute. A metric is
only called better or worse when every run of one arm is beyond every run of the
other; anything else is an overlap and makes no claim.

    python -m benchlib.ab_report --a a-1.json a-2.json --b b-1.json b-2.json
"""

from __future__ import annotations

import argparse
import json
import statistics
import sys
from dataclasses import dataclass
from pathlib import Path

# name -> (path into the result, True when a smaller number is better)
METRICS: dict[str, tuple[tuple[str, ...], bool]] = {
    "p50 latency, 1 at a time (ms)": (("latency", "concurrency_1", "p50_ms"), True),
    "p99 latency, 1 at a time (ms)": (("latency", "concurrency_1", "p99_ms"), True),
    "throughput, 8 at once (req/s)": (("latency", "concurrency_8", "throughput_rps"), False),
    "peak memory (bytes)": (("memory", "peak_rss_bytes"), True),
    "binary size (bytes)": (("artifacts", "binary_bytes"), True),
}


@dataclass(frozen=True)
class Row:
    metric: str
    a: float
    b: float
    change_percent: float
    verdict: str


def pick(result: dict, path: tuple[str, ...]) -> float:
    node: object = result
    for key in path:
        node = node[key]  # type: ignore[index]
    return float(node)  # type: ignore[arg-type]


def compare(a: list[dict], b: list[dict]) -> list[Row]:
    if not a or not b:
        raise ValueError("each arm needs at least one result")
    rows: list[Row] = []
    for metric, (path, lower_is_better) in METRICS.items():
        xs = [pick(r, path) for r in a]
        ys = [pick(r, path) for r in b]
        ma, mb = statistics.median(xs), statistics.median(ys)
        change = 0.0 if ma == 0 else (mb - ma) / ma * 100
        smaller = max(ys) < min(xs)
        larger = min(ys) > max(xs)
        if (smaller and lower_is_better) or (larger and not lower_is_better):
            verdict = "better"
        elif (larger and lower_is_better) or (smaller and not lower_is_better):
            verdict = "worse"
        else:
            verdict = "overlap: no claim"
        rows.append(Row(metric, ma, mb, change, verdict))
    return rows


def render(rows: list[Row], runs: tuple[int, int]) -> str:
    lines = [
        f"Arm A: {runs[0]} runs, arm B: {runs[1]} runs, same runner, alternating.",
        "",
        "| Metric | A median | B median | B against A | Verdict |",
        "|---|---:|---:|---:|---|",
    ]
    for r in rows:
        lines.append(f"| {r.metric} | {r.a:,.2f} | {r.b:,.2f} | {r.change_percent:+.1f}% | {r.verdict} |")
    return "\n".join(lines) + "\n"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="benchlib.ab_report")
    parser.add_argument("--a", nargs="+", type=Path, required=True)
    parser.add_argument("--b", nargs="+", type=Path, required=True)
    parser.add_argument("--out", type=Path)
    ns = parser.parse_args(argv)
    a = [json.loads(p.read_text()) for p in ns.a]
    b = [json.loads(p.read_text()) for p in ns.b]
    text = render(compare(a, b), (len(a), len(b)))
    if ns.out:
        ns.out.write_text(text)
    sys.stdout.write(text)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
