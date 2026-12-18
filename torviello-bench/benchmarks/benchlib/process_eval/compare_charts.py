# Copyright (c) 2026 Torviello.
"""Old-vs-new charts for an interleaved comparison: the evaluation's nine figures with both binaries drawn
and each process marked faster, slower or overlap, plus a change-per-process chart.

  python -m benchlib.process_eval.compare_charts <proof dir>

Reads `<dir>/after/old-*/results.json`, `<dir>/after/new-*/results.json` and, when present,
`<dir>/after/scaling-old/scaling.json` and `<dir>/after/scaling-new/scaling.json`; writes `<dir>/media/*.png|svg`.
Old is drawn in a neutral grey, new in the first series colour. Outcome marks carry a sign and a word,
never colour alone. An outcome is claimed only when every run is separated (see `compare.interleaved`).
"""

from __future__ import annotations

import json
import statistics
import sys
from pathlib import Path
from typing import Any

from benchlib.process_eval import compare
from benchlib.process_eval.charts import (
    GRID,
    SERIES,
    SURFACE,
    TEXT,
    TEXT_2,
    FuncFormatter,
    NullFormatter,
    _clean,
    _log_ticks,
    _ms,
    _save,
    _short,
    _title,
    plt,
)

OLD, NEW = "#a8a8a8", SERIES[0]
OLD_2, NEW_2 = "#f8c3a4", SERIES[1]  # the CPU series of the input-size chart: old light, new full
GOOD, BAD = "#0a7d33", "#c62f2f"
BAND = 0.05  # a level or step within ±5% of old is "about the same"


# Filled by build() from the runs' own metadata, so a legend never names a binary that was not measured.
_LABELS: dict[str, str] = {"old": "old", "new": "new", "n_old": "?", "n_new": "?"}


def _sha(runs: list[dict[str, Any]]) -> str:
    shas = sorted(
        {str(run.get("meta", {}).get("binary_sha256", ""))[:8] or "unknown" for run in runs}
    )
    return "/".join(shas)


def _mark(outcome: str, ratio: float) -> tuple[str, str]:
    """Label and ink for an interleaved outcome on a lower-is-better metric."""
    delta = f"{(ratio - 1) * 100:+.0f}%"
    if outcome == "faster":
        return f"faster {delta}", GOOD
    if outcome == "slower":
        return f"SLOWER {delta}", BAD
    return f"overlap {delta}", TEXT_2


def _trend(ratios: list[float], higher_is_better: bool | None) -> tuple[str, str]:
    """Label and ink for a set of per-level new/old ratios from single runs; None = neither direction is better."""
    up = sum(r > 1 + BAND for r in ratios)
    down = sum(r < 1 - BAND for r in ratios)
    median = sorted(ratios)[len(ratios) // 2]
    delta = f"median {(median - 1) * 100:+.0f}%"
    if up == len(ratios):
        return (
            f"higher at every level, {delta}",
            TEXT if higher_is_better is None else GOOD if higher_is_better else BAD,
        )
    if down == len(ratios):
        return (
            f"lower at every level, {delta}",
            TEXT if higher_is_better is None else BAD if higher_is_better else GOOD,
        )
    return f"mixed: {up} higher, {down} lower of {len(ratios)}, {delta}", TEXT_2


def _legend(fig: Any, y: float) -> None:
    handles = [plt.Line2D([], [], color=OLD, lw=6, label=f"Old ({_LABELS['old']})"),
               plt.Line2D([], [], color=NEW, lw=6, label=f"New ({_LABELS['new']})")]  # fmt: skip
    fig.legend(handles=handles, loc="upper right", ncol=2, fontsize=8, bbox_to_anchor=(0.99, y))


def _paired_bars(media: Path, name: str, cmp: dict[str, dict[str, Any]], metric: str, title: str,
                 subtitle: str, xlabel: str) -> list[str]:  # fmt: skip
    rows = sorted((r for r in cmp.values() if r[metric]["new_median"] > 0 and r[metric]["old_median"] > 0),
                  key=lambda r: r[metric]["new_median"])  # fmt: skip
    height = 0.34 * len(rows) + 1.6
    fig, ax = plt.subplots(figsize=(11, height))
    for i, r in enumerate(rows):
        m = r[metric]
        ax.barh(i + 0.19, m["old_median"], height=0.36, color=OLD, edgecolor=SURFACE, linewidth=1)
        ax.barh(i - 0.19, m["new_median"], height=0.36, color=NEW, edgecolor=SURFACE, linewidth=1)
        top = max(m["old_median"], m["new_median"])
        ax.text(top * 1.1, i - 0.19, _ms(round(m["new_median"], 3 if m["new_median"] < 1 else 1)),
                va="center", fontsize=6.5, color=TEXT_2)  # fmt: skip
        label, ink = _mark(m["outcome"], m["ratio"])
        ax.text(1.005, i, label, transform=ax.get_yaxis_transform(), va="center", fontsize=7, color=ink,
                fontweight="bold" if m["outcome"] != "overlap" else "normal")  # fmt: skip
    ax.set_xscale("log")
    ax.set_yticks(
        range(len(rows)), [_short(f"{r['process_id']}  {r['name']}") for r in rows], fontsize=7.5
    )
    ax.set_ylim(-0.7, len(rows) - 0.3)
    ax.xaxis.set_major_formatter(FuncFormatter(_ms))
    ax.xaxis.set_minor_formatter(NullFormatter())
    ax.set_xlabel(xlabel)
    low = min(min(r[metric]["old_median"], r[metric]["new_median"]) for r in rows)
    high = max(max(r[metric]["old_median"], r[metric]["new_median"]) for r in rows)
    ax.set_xlim(low / 1.5, high * 5)
    _clean(ax)
    fig.subplots_adjust(left=0.36, right=0.83, top=1 - 0.85 / height, bottom=0.55 / height)
    _title(fig, title, subtitle)
    _legend(fig, 1 - 0.05 / height)
    return _save(fig, media, name)


def _lifecycle(media: Path, cmp: dict[str, dict[str, Any]]) -> list[str]:
    picked = sorted((cmp[p] for p in ("E01", "E03", "E16", "E27", "E10", "E20") if p in cmp),
                    key=lambda r: r["wall_ms_p50"]["new_median"])  # fmt: skip
    fig, axes = plt.subplots(1, 2, figsize=(12, 3.9), sharey=True)
    for ax, metric, label in (
        (axes[0], "wall_ms_p50", "Wall time p50"),
        (axes[1], "cpu_ms_per_op", "Engine CPU per operation"),
    ):
        for i, r in enumerate(picked):
            m = r[metric]
            ax.barh(
                i + 0.19, m["old_median"], height=0.36, color=OLD, edgecolor=SURFACE, linewidth=1
            )
            ax.barh(
                i - 0.19, m["new_median"], height=0.36, color=NEW, edgecolor=SURFACE, linewidth=1
            )
            text, ink = _mark(m["outcome"], m["ratio"])
            ax.text(max(m["old_median"], m["new_median"]) * 1.12, i, f"{_ms(round(m['new_median'], 2))}  {text}",
                    va="center", fontsize=7, color=ink)  # fmt: skip
        ax.set_xscale("log")
        ax.xaxis.set_major_formatter(FuncFormatter(_ms))
        ax.xaxis.set_minor_formatter(NullFormatter())
        ax.set_xlim(
            0.03, max(max(r[metric]["old_median"], r[metric]["new_median"]) for r in picked) * 60
        )
        ax.set_title(label, fontsize=9, loc="left")
        _clean(ax)
    axes[0].set_yticks(
        range(len(picked)),
        [_short(f"{r['process_id']}  {r['name']}", 44) for r in picked],
        fontsize=8,
    )
    fig.subplots_adjust(left=0.24, right=0.99, top=0.76, bottom=0.10, wspace=0.08)
    _title(
        fig,
        "Lifecycle: wall time and engine CPU, old vs new",
        f"Start, shutdown, model load/unload and local download. Median of {_LABELS['n_old']} old and {_LABELS['n_new']} new interleaved runs. Log scale.",
    )
    _legend(fig, 0.995)
    return _save(fig, media, "03-lifecycle-wall-vs-cpu")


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


def _small_multiples(media: Path, name: str, old: list[dict[str, Any]], new: list[dict[str, Any]], key: str,
                     title: str, subtitle: str, fmt: Any, higher_is_better: bool | None, logy: bool = False) -> list[str]:  # fmt: skip
    before = {(r["eval_id"], r["clients"]): r for r in old}
    groups: dict[str, list[dict[str, Any]]] = {}
    for row in new:
        groups.setdefault(f"{row['eval_id']}  {row['name']}", []).append(row)
    columns = 4
    lines = (len(groups) + columns - 1) // columns
    fig, axes = plt.subplots(lines, columns, figsize=(13, 2.9 * lines + 1.1), squeeze=False)
    for ax, (label, series) in zip(axes.flat, groups.items(), strict=False):
        series.sort(key=lambda r: r["clients"])
        pairs = [
            (before[(r["eval_id"], r["clients"])], r)
            for r in series
            if (r["eval_id"], r["clients"]) in before
        ]
        xs = [b["clients"] for _, b in pairs]
        for side, color, style in ((0, OLD, "--"), (1, NEW, "-")):
            rows = [p[side] for p in pairs]
            ys = [r[key] for r in rows]
            ax.plot(xs, ys, color=color, linestyle=style, marker="o", markersize=4.5, markeredgecolor=SURFACE,
                    markeredgewidth=1.5)  # fmt: skip
            bad = [(x, y) for x, y, r in zip(xs, ys, rows, strict=True) if not r.get("valid", True)]
            if bad:
                ax.plot(*zip(*bad, strict=True), linestyle="none", marker="o", markersize=6, markerfacecolor=SURFACE,
                        markeredgecolor=color, markeredgewidth=1.5)  # fmt: skip
        ax.set_xscale("log", base=2)
        ax.set_xticks(xs, [str(x) for x in xs], fontsize=7)
        ax.xaxis.set_minor_formatter(NullFormatter())
        if logy:
            ax.set_yscale("log")
            _log_ticks(ax.yaxis)
        ax.yaxis.set_major_formatter(FuncFormatter(fmt))
        ax.yaxis.set_minor_formatter(NullFormatter())
        ax.tick_params(axis="y", labelsize=7, labelcolor=TEXT_2)
        ax.set_title(label, fontsize=8, loc="left", pad=16)
        ratios = [b[key] / a[key] for a, b in pairs if a[key] > 0]
        if ratios:
            text, ink = _trend(ratios, higher_is_better)
            ax.text(0, 1.03, f"new vs old: {text}", transform=ax.transAxes, fontsize=6.8, color=ink,
                    fontweight="bold" if ink != TEXT_2 else "normal")  # fmt: skip
        ax.margins(y=0.2)
        for side in ("top", "right"):
            ax.spines[side].set_visible(False)
        ax.grid(axis="x", visible=False)
    for ax in list(axes.flat)[len(groups) :]:
        ax.set_visible(False)
    fig.supxlabel("Concurrent clients (log2)", fontsize=8, color=TEXT_2)
    handles = [plt.Line2D([], [], color=OLD, linestyle="--", marker="o", label=f"Old ({_LABELS['old']})"),
               plt.Line2D([], [], color=NEW, marker="o", label=f"New ({_LABELS['new']})"),
               plt.Line2D([], [], color=TEXT_2, linestyle="none", marker="o", markerfacecolor=SURFACE,
                          label="Hollow = invalid level (other processes > 2 cores)")]  # fmt: skip
    fig.legend(
        handles=handles,
        loc="upper right",
        ncol=3,
        fontsize=7.5,
        bbox_to_anchor=(0.99, 1 - 0.05 / fig.get_figheight()),
    )
    fig.subplots_adjust(
        left=0.06,
        right=0.98,
        top=1 - 1.0 / fig.get_figheight(),
        bottom=0.10,
        hspace=0.75,
        wspace=0.28,
    )
    _title(fig, title, subtitle)
    return _save(fig, media, name)


def _input_size(media: Path, old: list[dict[str, Any]], new: list[dict[str, Any]]) -> list[str]:
    before = {(r["sweep"], r["size"]): r for r in old}
    sweeps: dict[str, list[dict[str, Any]]] = {}
    for row in new:
        sweeps.setdefault(row["sweep"], []).append(row)
    columns = 3
    lines = (len(sweeps) + columns - 1) // columns
    fig, axes = plt.subplots(lines, columns, figsize=(13, 3.2 * lines + 1.2), squeeze=False)
    for ax, (sweep, steps) in zip(axes.flat, sweeps.items(), strict=False):
        steps = [
            s
            for s in steps
            if (s["sweep"], s["size"]) in before
            and all(str(c).startswith("2") for c in s["statuses"])
        ]
        xs = [s["size"] for s in steps]
        for metric, (c_old, c_new) in (
            ("wall_ms_p50", (OLD, NEW)),
            ("cpu_ms_per_op", (OLD_2, NEW_2)),
        ):
            ax.plot(xs, [before[(s["sweep"], s["size"])][metric] for s in steps], color=c_old, linestyle="--", marker="o",
                    markersize=4, markeredgecolor=SURFACE, markeredgewidth=1.2)  # fmt: skip
            ax.plot(xs, [s[metric] for s in steps], color=c_new, marker="o", markersize=4.5,
                    markeredgecolor=SURFACE, markeredgewidth=1.5)  # fmt: skip
        ratios = [
            s["cpu_ms_per_op"] / before[(s["sweep"], s["size"])]["cpu_ms_per_op"] for s in steps
        ]
        text, ink = _trend(ratios, higher_is_better=False)
        ax.text(0, 1.03, f"CPU new vs old: {text.replace('level', 'step')}", transform=ax.transAxes, fontsize=6.8,
                color=ink, fontweight="bold" if ink != TEXT_2 else "normal")  # fmt: skip
        ax.set_xscale("log")
        ax.set_yscale("log")
        _log_ticks(ax.yaxis)
        ax.yaxis.set_major_formatter(FuncFormatter(_ms))
        ax.yaxis.set_minor_formatter(NullFormatter())
        ax.xaxis.set_minor_formatter(NullFormatter())
        ax.set_xticks(xs, [s["name"] for s in steps], fontsize=6.5, rotation=30, ha="right")
        ax.tick_params(axis="y", labelsize=7, labelcolor=TEXT_2)
        ax.set_title(sweep, fontsize=8, loc="left", pad=16)
        ax.margins(x=0.08, y=0.25)
        for side in ("top", "right"):
            ax.spines[side].set_visible(False)
    for ax in list(axes.flat)[len(sweeps) :]:
        ax.set_visible(False)
    handles = [plt.Line2D([], [], color=OLD, linestyle="--", marker="o", label="Wall p50, old"),
               plt.Line2D([], [], color=NEW, marker="o", label="Wall p50, new"),
               plt.Line2D([], [], color=OLD_2, linestyle="--", marker="o", label="Engine CPU / op, old"),
               plt.Line2D([], [], color=NEW_2, marker="o", label="Engine CPU / op, new")]  # fmt: skip
    fig.legend(
        handles=handles,
        loc="upper right",
        ncol=4,
        fontsize=7.5,
        bbox_to_anchor=(0.99, 1 - 0.3 / fig.get_figheight()),
    )
    fig.subplots_adjust(
        left=0.06,
        right=0.98,
        top=1 - 1.1 / fig.get_figheight(),
        bottom=0.12,
        hspace=0.9,
        wspace=0.25,
    )
    _title(
        fig,
        "Scaling with input size (1 client), old vs new",
        "Wall p50 and engine CPU per request as the input grows. Log-log. One run per binary: the marks "
        "show direction, not proof.",
    )
    return _save(fig, media, "09-scaling-input-size")


def _change(media: Path, cmp: dict[str, dict[str, Any]]) -> list[str]:
    rows = sorted(
        (r for r in cmp.values() if r["cpu_ms_per_op"]["old_median"] > 0),
        key=lambda r: r["cpu_ms_per_op"]["ratio"],
    )
    height = 0.2 * len(rows) + 1.8
    fig, axes = plt.subplots(1, 2, figsize=(12, height), sharey=True)
    inks = {"faster": GOOD, "slower": BAD, "overlap": TEXT_2}
    for ax, metric, label in (
        (axes[0], "wall_ms_p50", "Wall p50"),
        (axes[1], "cpu_ms_per_op", "Engine CPU per operation"),
    ):
        for i, r in enumerate(rows):
            m = r[metric]
            lo, hi = min(m["new"]) / m["old_median"], max(m["new"]) / m["old_median"]
            ink = inks[m["outcome"]]
            ax.plot([lo, hi], [i, i], color=ink, linewidth=1.2, alpha=0.6)
            ax.plot(m["ratio"], i, marker="o" if m["outcome"] == "overlap" else "D", markersize=5,
                    color=ink, markeredgecolor=SURFACE, markeredgewidth=1)  # fmt: skip
        ax.axvline(1, color=TEXT_2, linewidth=1)
        ax.set_xscale("log")
        ax.set_xticks([0.25, 0.5, 1, 2, 4], ["0.25×", "0.5×", "1×", "2×", "4×"])
        ax.xaxis.set_minor_formatter(NullFormatter())
        ax.set_xlim(0.22, 4.6)
        ax.set_title(f"{label}: new / old", fontsize=9, loc="left")
        _clean(ax)
        ax.grid(axis="x", visible=True, color=GRID)
    axes[0].set_yticks(
        range(len(rows)), [_short(f"{r['process_id']}  {r['name']}", 46) for r in rows], fontsize=7
    )
    axes[0].set_ylim(-0.7, len(rows) - 0.3)
    handles = [plt.Line2D([], [], color=GOOD, marker="D", linestyle="none", label="faster: every new run below every old run"),
               plt.Line2D([], [], color=BAD, marker="D", linestyle="none", label="SLOWER: every new run above every old run"),
               plt.Line2D([], [], color=TEXT_2, marker="o", linestyle="none", label="overlap: no claim")]  # fmt: skip
    fig.legend(
        handles=handles, loc="lower left", ncol=3, fontsize=7.5, bbox_to_anchor=(0.01, 0.003)
    )
    fig.subplots_adjust(
        left=0.27, right=0.98, top=1 - 1.0 / height, bottom=0.75 / height, wspace=0.06
    )
    _title(
        fig,
        "Change per process, new / old",
        f"Marker = median of {_LABELS['n_new']} new runs over median of {_LABELS['n_old']} old runs; line = range of the new runs. Left of 1× is "
        "better. Sorted by CPU change.",
    )
    return _save(fig, media, "10-change-per-process")


def _runs(after: Path, side: str) -> list[dict[str, Any]]:
    return [json.loads(p.read_text()) for p in sorted(after.glob(f"{side}-*/results.json"))]


def build(out: Path) -> list[str]:
    after = out / "after"
    old, new = _runs(after, "old"), _runs(after, "new")
    _LABELS.update(old=_sha(old), new=_sha(new), n_old=str(len(old)), n_new=str(len(new)))
    old_rows = [{r["process_id"]: r for r in run["processes"]} for run in old]
    new_rows = [{r["process_id"]: r for r in run["processes"]} for run in new]
    cmp: dict[str, dict[str, Any]] = {}
    for record in compare.interleaved(old_rows, new_rows):
        cmp.setdefault(
            record["process_id"], {"process_id": record["process_id"], "name": record["name"]}
        )[record["metric"]] = record
    timed = {pid: r for pid, r in cmp.items() if pid != "E02"}
    media = out / "media"
    media.mkdir(exist_ok=True)
    names = {pid: r["name"] for pid, r in cmp.items()}
    n = f"{len(old)} + {len(new)}"
    written = _paired_bars(media, "01-wall-time-per-process", timed, "wall_ms_p50", "Wall time per process, old vs new",
                           f"Client round trip p50, one client; median of {n} interleaved runs. Log scale. Right: "
                           "change and outcome.", "Wall time p50")  # fmt: skip
    written += _paired_bars(media, "02-engine-cpu-per-process", timed, "cpu_ms_per_op", "Engine CPU per process, old vs new",
                            f"Engine user + system CPU per operation; median of {n} interleaved runs. Log scale. "
                            "Right: change and outcome.", "CPU per operation")  # fmt: skip
    written += _lifecycle(media, cmp)
    written += _stages(media, [r["stages"] for r in old], [r["stages"] for r in new], names)
    s_old, s_new = after / "scaling-old" / "scaling.json", after / "scaling-new" / "scaling.json"
    if s_old.exists() and s_new.exists():
        a, b = json.loads(s_old.read_text()), json.loads(s_new.read_text())
        note = " One sweep per binary, old right before new; hollow = invalid level."

        def count(v: float, _: object = None) -> str:
            return f"{v:,.0f}" if v >= 10 else f"{v:,.1f}"

        written += _small_multiples(media, "05-scaling-throughput", a["concurrency"], b["concurrency"], "rps",
                                    "Throughput vs concurrent clients, old vs new", "Requests per second (oha closed loop)." + note,
                                    count, higher_is_better=True)  # fmt: skip
        written += _small_multiples(media, "06-scaling-latency-p95", a["concurrency"], b["concurrency"], "p95_ms",
                                    "p95 latency vs concurrent clients, old vs new", "Client p95 latency; log scale." + note,
                                    _ms, higher_is_better=False, logy=True)  # fmt: skip
        written += _small_multiples(media, "07-scaling-engine-cores", a["concurrency"], b["concurrency"], "engine_cores",
                                    "Engine CPU vs concurrent clients, old vs new",
                                    "Cores the engine kept busy (1.0 = one core). More cores at higher throughput is not worse." + note,
                                    lambda v, _=None: f"{v:.1f}", higher_is_better=None)  # fmt: skip
        written += _small_multiples(media, "08-scaling-memory", a["concurrency"], b["concurrency"], "rss_peak_mib",
                                    "Engine memory vs concurrent clients, old vs new", "Peak resident memory (MiB)." + note,
                                    lambda v, _=None: f"{v:,.0f} MiB", higher_is_better=False)  # fmt: skip
        written += _input_size(media, a["input_size"], b["input_size"])
    written += _change(media, cmp)
    return written


if __name__ == "__main__":
    for name in build(Path(sys.argv[1])):
        print(name)
