# Copyright (c) 2026 Torviello.
"""The stage-breakdown chart of the old-vs-new comparison (chart 04)."""

from __future__ import annotations

import statistics
from pathlib import Path
from typing import Any

from benchlib.process_eval.charts import (
    SERIES,
    SURFACE,
    TEXT,
    TEXT_2,
    _clean,
    _ms,
    _save,
    _short,
    _title,
    plt,
)
from benchlib.process_eval.compare_style import BAD, GOOD

STAGE_PARTS = [
    ("prepare_us_p50", "Decode + preprocess"),
    ("wait_us_p50", "Admitted to permit work"),
    ("run_us_p50", "Permit work (forward; decode on detect/stt)"),
    ("outside", "Outside logged stages: HTTP, auth, parse, respond"),
]


STAGE_FIELDS = ("wall_ms_p50", "prepare_us_p50", "wait_us_p50", "run_us_p50")


def _median_stages(runs: list[list[dict[str, Any]]]) -> list[dict[str, Any]]:
    """One stage row per process: the median of each field over all runs, plus every run's wall for the separation check."""
    rows: dict[str, dict[str, Any]] = {}
    for run in runs:
        for stage in run:
            row = rows.setdefault(
                stage["eval_id"],
                {"eval_id": stage["eval_id"], "route": stage["route"], "walls": []},
            )
            row["walls"].append(stage["wall_ms_p50"])
            for field in STAGE_FIELDS:
                row.setdefault(field, []).append(stage.get(field))
    for row in rows.values():
        for field in STAGE_FIELDS:
            values = [v for v in row[field] if v is not None]
            row[field] = statistics.median(values) if values else None
    return list(rows.values())


def _stages(
    media: Path,
    old_runs: list[list[dict[str, Any]]],
    new_runs: list[list[dict[str, Any]]],
    names: dict[str, str],
) -> list[str]:
    before = {s["eval_id"]: s for s in _median_stages(old_runs)}
    pairs = [(before[s["eval_id"]], s) for s in _median_stages(new_runs) if s["eval_id"] in before]
    height = 0.75 * len(pairs) + 1.9
    fig, ax = plt.subplots(figsize=(11, height))
    ticks, labels = [], []
    for index, (a, b) in enumerate(pairs):
        for offset, stage, tag in ((-0.2, a, "old"), (0.2, b, "new")):
            wall_us = stage["wall_ms_p50"] * 1000
            parts = {key: float(stage.get(key) or 0) for key, _ in STAGE_PARTS[:3]}
            parts["outside"] = max(0.0, wall_us - sum(parts.values()))
            total = sum(parts.values()) or 1.0
            left = 0.0
            for slot, (key, label) in enumerate(STAGE_PARTS):
                width = parts[key] / total
                ax.barh(index + offset, width, left=left, height=0.36, color=SERIES[slot], edgecolor=SURFACE,
                        linewidth=2, alpha=0.45 if tag == "old" else 1.0,
                        label=label if index == 0 and tag == "new" else None)  # fmt: skip
                if width >= 0.10:
                    ink = "#ffffff" if slot == 0 and tag == "new" else TEXT
                    ax.text(
                        left + width / 2,
                        index + offset,
                        f"{width:.0%}",
                        ha="center",
                        va="center",
                        fontsize=6.5,
                        color=ink,
                    )
                left += width
            ax.text(-0.01, index + offset, tag, ha="right", va="center", fontsize=6.5, color=TEXT_2)
            ax.text(
                1.01,
                index + offset,
                _ms(round(wall_us / 1000, 3)),
                va="center",
                fontsize=7,
                color=TEXT_2,
            )
        ratio = b["wall_ms_p50"] / a["wall_ms_p50"]
        separated_up, separated_down = (
            min(b["walls"]) > max(a["walls"]),
            max(b["walls"]) < min(a["walls"]),
        )
        ink = BAD if separated_up else GOOD if separated_down else TEXT_2
        ax.text(
            1.09,
            index,
            f"{(ratio - 1) * 100:+.0f}%",
            va="center",
            fontsize=7.5,
            color=ink,
            fontweight="bold",
        )
        ticks.append(index)
        labels.append(_short(f"{b['eval_id']}  {names.get(b['eval_id'], b['route'])}", 46))
    ax.set_yticks(ticks, labels, fontsize=7.5)
    ax.tick_params(axis="y", pad=22)
    ax.set_xlim(0, 1.16)
    ax.set_xticks([0, 0.25, 0.5, 0.75, 1], ["0%", "25%", "50%", "75%", "100%"])
    ax.invert_yaxis()
    fig.legend(
        *ax.get_legend_handles_labels(),
        loc="lower left",
        bbox_to_anchor=(0.01, 0.005),
        ncol=4,
        fontsize=7.5,
    )
    _clean(ax)
    fig.subplots_adjust(left=0.33, right=0.93, top=1 - 0.95 / height, bottom=0.7 / height)
    _title(
        fig,
        "Where an inference request spends its time, old vs new",
        f"Share of client p50 wall per stage; old (faded) above new; median of {len(old_runs)} old and {len(new_runs)} new "
        "debug-log runs.\nRight: median p50 wall, then new vs old; coloured only when every new run is beyond every "
        "old run, grey means overlap (no claim).\nOn /infer the forward runs before the permit "
        "step, so its wait covers parse + forward and its permit work is response encoding.",
    )
    return _save(fig, media, "04-inference-stage-shares")
