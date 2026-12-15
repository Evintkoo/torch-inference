# Copyright (c) 2026 Torviello.
"""The workbook as Markdown: Summary, Inventory (with measured cost), Evaluation, Stages.

Built from the same `results.json` and `inventory.json` as the workbook, so the two never
disagree. Derived columns (throughput, CPU share, time outside the logged stages) use the
same formulas as the workbook's cells.
"""

from __future__ import annotations

from typing import Any


def _cell(value: Any, digits: int | None = None) -> str:
    if value is None or value == "":
        return "—"
    if digits is not None and isinstance(value, (int, float)):
        return f"{value:,.{digits}f}"
    return str(value).replace("|", "\\|").replace("\n", " ")


def _table(headers: list[str], rows: list[list[str]]) -> str:
    lines = ["| " + " | ".join(headers) + " |", "|" + "---|" * len(headers)]
    lines += ["| " + " | ".join(row) + " |" for row in rows]
    return "\n".join(lines)


def _statuses(statuses: dict[str, int]) -> str:
    return ", ".join(f"{key} ×{count}" for key, count in sorted(statuses.items()))


def render(results: dict[str, Any], inventory: list[dict[str, Any]]) -> str:
    meta, processes, stages = results["meta"], results["processes"], results["stages"]
    by_id = {row["process_id"]: row for row in processes}
    parts = [
        "# Engine per-process evaluation — tables",
        "",
        "Markdown copy of `engine-process-evaluation.xlsx`, generated from `results.json` and "
        "`inventory.json` by `benchlib.process_eval.report`. Findings and context are in "
        "[README.md](README.md). Wall = client round trip; CPU = engine user+system time; "
        "CPU util is in percent of one core; RSS in MiB.",
        "",
        "## Summary",
        "",
        _table(["Item", "Value"], [[_cell(k), _cell(v)] for k, v in meta["summary_rows"]]),
        "",
        "## Evaluation",
        "",
    ]
    eval_rows = []
    for row in processes:
        mean = row["wall_ms_mean"]
        eval_rows.append([
            row["process_id"], _cell(row["name"]), _cell(row["area"]), _cell(row["iterations"], 0),
            _cell(row["wall_ms_p50"], 3), _cell(row["wall_ms_p95"], 3), _cell(row["wall_ms_p99"], 3),
            _cell(row["cpu_ms_per_op"], 3), _cell(row["cpu_util_pct"], 1),
            _cell(row["rss_peak_mib"], 1), _cell(row["rss_delta_mib"], 1),
            _cell(1000 / mean if mean > 0 else 0, 1), _cell(_statuses(row["statuses"])),
            _cell(row["load_avg_1m"], 1),
        ])  # fmt: skip
    parts += [
        _table(
            ["ID", "Operation", "Area", "N", "Wall p50 ms", "Wall p95 ms", "Wall p99 ms",
             "CPU ms/op", "CPU util %", "RSS peak", "RSS Δ", "Ops/s at c=1", "Statuses", "Load 1m"],
            eval_rows,
        ),  # fmt: skip
        "",
        "Notes per row:",
        "",
    ]
    parts += [f"- **{row['process_id']}** — {row['notes']}" for row in processes if row.get("notes")]
    parts += ["", "## Stages", "", "Engine debug-log split of inference requests (separate run, "
              "`TORCH_PREPARE_SLOTS=4`). Times in µs except wall.", ""]  # fmt: skip
    stage_rows = []
    for stage in stages:
        logged = sum(stage.get(key) or 0 for key in ("prepare_us_p50", "wait_us_p50", "run_us_p50"))
        stage_rows.append([
            stage["eval_id"], _cell(stage["route"]), _cell(stage["samples"], 0),
            _cell(stage["wall_ms_p50"], 3), _cell(stage["prepare_us_p50"], 0),
            _cell(stage["wait_us_p50"], 0), _cell(stage["run_us_p50"], 0), _cell(stage["run_us_p95"], 0),
            _cell(max(0.0, stage["wall_ms_p50"] - logged / 1000), 3),
        ])  # fmt: skip
    parts += [
        _table(
            ["ID", "Route", "Samples", "Client wall p50 ms", "Decode+preprocess p50",
             "Admitted→forward start p50", "Work inside permit p50", "Work inside permit p95",
             "Outside logged stages p50 ms"],
            stage_rows,
        ),  # fmt: skip
        "",
        "## Inventory",
        "",
        "Measured columns come from the Eval row named in *Eval*; for a *Stage* row they are the "
        "parent operation's totals, not the stage alone.",
        "",
    ]
    inv_rows = []
    for item in inventory:
        measured = by_id.get(item.get("eval_id") or "")
        inv_rows.append([
            item["id"], _cell(item["area"]), _cell(item["process"]), _cell(item["description"]),
            f"`{_cell(item['source'])}`", _cell(item["feature_gate"]), _cell(item.get("eval_id")),
            _cell(item["measurement"]),
            _cell(measured["wall_ms_p50"], 3) if measured else "—",
            _cell(measured["cpu_ms_per_op"], 3) if measured else "—",
            _cell(measured["rss_peak_mib"], 1) if measured else "—",
        ])  # fmt: skip
    parts.append(
        _table(
            ["ID", "Area", "Process", "What it does", "Source", "Feature", "Eval", "Measurement",
             "Wall p50 ms", "CPU ms/op", "RSS peak"],
            inv_rows,
        )  # fmt: skip
    )
    return "\n".join(parts) + "\n"
