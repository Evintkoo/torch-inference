# Copyright (c) 2026 Torviello.
"""`report.md` for a lane report dir: verdict and margin table of `lane_results.json`.

Reads `lane_results.json` (written by `lane_live.run_lane`) and the hash-checked `frozen.json`;
starts nothing. Exit code is the lane's own: 1 if any verdict cell is not won, else 0.
"""

from __future__ import annotations

import json
from pathlib import Path

from benchlib import frozen
from benchlib.lane import CellVerdict, LaneStopped
from benchlib.lane_plan import cell_key, exit_code

HEADER = (
    "| workload | clients | class | verdict | ratio median | ratio min | p99 ratio | spread "
    "| shed | seconds | latency |\n|---|---|---|---|---|---|---|---|---|---|---|"
)


def load_results(out: Path) -> dict[str, dict[int, CellVerdict]]:
    raw = json.loads((out / "lane_results.json").read_text(encoding="utf-8"))
    return {w: {int(k): CellVerdict(**v) for k, v in per.items()} for w, per in raw.items()}


def _state(v: CellVerdict) -> str:
    return "informational" if v.informational else ("WON" if v.won else "LOST")


def render(out: Path) -> tuple[str, int]:
    """The report text and the exit code; a frozen.json edited after its write stops it (F13)."""
    results = load_results(out)
    seconds: dict[str, int] = {}
    p95: list[str] = []
    if (path := out / "frozen.json").exists():
        try:
            values = frozen.check_frozen(path)
            seconds, p95 = values.get("cell_seconds", {}), values.get("p95_cells", [])
        except ValueError as error:
            raise LaneStopped(f"frozen values refused: {error}", "freeze") from None
    rows, below = [], []
    for workload, per in results.items():
        for clients, v in sorted(per.items()):
            key = cell_key(workload, clients)
            label = "p95" if key in p95 else v.latency
            rows.append(
                f"| {workload} | {clients} | {v.cls} | {_state(v)} | {v.ratio_median:.4f} "
                f"| {v.ratio_min:.4f} | {v.p99_ratio_median:.4f} | {v.engine_spread:.4f} "
                f"| {v.shed} | {seconds.get(key, '')} | {label} |"
            )
            if not v.meets_bar:
                below.append(f"- {workload} c={clients} ({v.cls}, ratio {v.ratio_median:.4f})")
    text = "\n".join(
        [
            "# Throughput lane report",
            "",
            "Margin and verdict table (per cell; shed counts engine sheds and 429s):",
            "",
            HEADER,
            *rows,
            "",
            "## Cells below their class bar",
            "",
            *(below or ["none"]),
            "",
        ]
    )
    return text, exit_code(results)


def write_report(out: Path) -> int:
    text, code = render(out)
    (out / "report.md").write_text(text, encoding="utf-8")
    return code
