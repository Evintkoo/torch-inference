# Copyright (c) 2026 Torviello.
"""Static charts of the per-process evaluation (PNG for the workbook, SVG for the docs).

  python -m benchlib.process_eval.charts <report dir>

Reads `results.json` (and `scaling.json` when present) and writes `media/*.png|svg`.
Colours are the dataviz reference palette's light-mode slots in fixed order (validated
adjacent-safe); text uses text inks, never series colours; grids are solid hairlines;
one y-scale per chart (different measures go to separate charts or small multiples).
"""

from __future__ import annotations

import json
import sys
from pathlib import Path
from typing import Any

import matplotlib

from benchlib.process_eval.console import emit

matplotlib.use("Agg")
import matplotlib.pyplot as plt  # noqa: E402
from matplotlib.ticker import FuncFormatter, LogLocator, NullFormatter  # noqa: E402

SURFACE, TEXT, TEXT_2, GRID = "#ffffff", "#191919", "#666666", "#e6e6e6"
SERIES = ["#257de0", "#f47230", "#00b894", "#f2a600", "#ee7fac", "#008a17", "#6a4ce2", "#ec4647"]
DPI = 150

plt.rcParams.update({
    "font.family": "sans-serif",
    "font.sans-serif": ["Helvetica Neue", "Helvetica", "Arial", "DejaVu Sans"],
    "font.size": 9,
    "axes.edgecolor": GRID,
    "axes.linewidth": 0.8,
    "axes.labelcolor": TEXT_2,
    "axes.titlecolor": TEXT,
    "axes.titlesize": 10,
    "axes.titleweight": "bold",
    "axes.grid": True,
    "grid.color": GRID,
    "grid.linewidth": 0.8,
    "grid.linestyle": "-",
    "xtick.color": TEXT_2,
    "ytick.color": TEXT_2,
    "xtick.labelcolor": TEXT_2,
    "ytick.labelcolor": TEXT,
    "figure.facecolor": SURFACE,
    "axes.facecolor": SURFACE,
    "legend.frameon": False,
    "legend.labelcolor": TEXT,
    "lines.linewidth": 2,
    "lines.solid_capstyle": "round",
    "lines.solid_joinstyle": "round",
})  # fmt: skip


def _ms(value: float, _: object = None) -> str:
    """Milliseconds as s / ms / µs with three significant figures."""
    if value >= 1000:
        return f"{value / 1000:.3g} s"
    if value >= 1:
        return f"{value:.3g} ms"
    return f"{value * 1000:.3g} µs"


def _log_ticks(axis: Any) -> None:
    """Label 1-2-5 steps on a log axis so a short span still carries several values."""
    axis.set_major_locator(LogLocator(base=10, subs=(1.0, 2.0, 5.0)))
    axis.set_minor_formatter(NullFormatter())


def _short(text: str, limit: int = 58) -> str:
    return text if len(text) <= limit else text[: limit - 1].rstrip() + "…"


def _clean(ax: Any, axis: str = "x") -> None:
    for side in ("top", "right"):
        ax.spines[side].set_visible(False)
    ax.grid(axis="y" if axis == "x" else "x", visible=False)
    ax.set_axisbelow(True)


def _title(fig: Any, title: str, subtitle: str) -> None:
    fig.text(0.01, 0.995, title, ha="left", va="top", fontsize=12, fontweight="bold", color=TEXT)
    fig.text(
        0.01,
        0.995 - 0.33 / fig.get_figheight(),
        subtitle,
        ha="left",
        va="top",
        fontsize=9,
        color=TEXT_2,
    )


def _save(fig: Any, media: Path, name: str) -> list[str]:
    fig.savefig(media / f"{name}.png", dpi=DPI, facecolor=SURFACE)
    fig.savefig(media / f"{name}.svg", facecolor=SURFACE)
    plt.close(fig)
    return [f"{name}.png", f"{name}.svg"]


def _ranked_bars(media: Path, name: str, rows: list[dict[str, Any]], key: str, title: str, subtitle: str,
                 xlabel: str) -> list[str]:  # fmt: skip
    rows = sorted((r for r in rows if r[key] > 0), key=lambda r: r[key])
    height = 0.22 * len(rows) + 1.3
    fig, ax = plt.subplots(figsize=(10, height))
    labels = [_short(f"{r['process_id']}  {r['name']}") for r in rows]
    values = [r[key] for r in rows]
    ax.barh(range(len(rows)), values, height=0.62, color=SERIES[0], edgecolor=SURFACE, linewidth=1)
    ax.set_xscale("log")
    ax.set_yticks(range(len(rows)), labels, fontsize=7.5)
    ax.set_ylim(-0.6, len(rows) - 0.4)
    ax.xaxis.set_major_formatter(FuncFormatter(_ms))
    ax.xaxis.set_minor_formatter(NullFormatter())
    ax.set_xlabel(xlabel)
    for index, value in enumerate(values):
        ax.text(
            value * 1.08,
            index,
            _ms(round(value, 3 if value < 1 else 1)),
            va="center",
            fontsize=7,
            color=TEXT_2,
        )
    ax.set_xlim(min(values) / 1.5, max(values) * 4)
    _clean(ax)
    fig.subplots_adjust(left=0.42, right=0.98, top=1 - 0.75 / height, bottom=0.55 / height)
    _title(fig, title, subtitle)
    return _save(fig, media, name)


def _lifecycle(media: Path, rows: list[dict[str, Any]]) -> list[str]:
    picked = [r for r in rows if r["process_id"] in {"E01", "E03", "E16", "E27", "E10", "E20"}]
    picked.sort(key=lambda r: r["wall_ms_p50"])
    fig, ax = plt.subplots(figsize=(10, 3.6))
    positions = range(len(picked))
    width = 0.36
    ax.barh(
        [p + width / 2 for p in positions],
        [r["wall_ms_p50"] for r in picked],
        height=width,
        color=SERIES[0],
        edgecolor=SURFACE,
        linewidth=1,
        label="Wall time p50",
    )
    ax.barh([p - width / 2 for p in positions], [r["cpu_ms_per_op"] for r in picked], height=width,
            color=SERIES[1], edgecolor=SURFACE, linewidth=1, label="Engine CPU per operation")  # fmt: skip
    for p, r in zip(positions, picked, strict=True):
        ax.text(
            r["wall_ms_p50"] * 1.08,
            p + width / 2,
            _ms(round(r["wall_ms_p50"], 1)),
            va="center",
            fontsize=7,
            color=TEXT_2,
        )
        ax.text(
            r["cpu_ms_per_op"] * 1.08,
            p - width / 2,
            _ms(round(r["cpu_ms_per_op"], 1)),
            va="center",
            fontsize=7,
            color=TEXT_2,
        )
    ax.set_xscale("log")
    ax.xaxis.set_major_formatter(FuncFormatter(_ms))
    ax.xaxis.set_minor_formatter(NullFormatter())
    ax.set_yticks(
        list(positions), [_short(f"{r['process_id']}  {r['name']}") for r in picked], fontsize=8
    )
    ax.set_xlim(0.1, max(r["wall_ms_p50"] for r in picked) * 4)
    ax.legend(loc="lower right", fontsize=8)
    _clean(ax)
    fig.subplots_adjust(left=0.36, right=0.98, top=0.80, bottom=0.14)
    _title(
        fig,
        "Lifecycle: wall time and engine CPU",
        "Start, shutdown, model load/unload and local download (p50 wall; CPU per operation). Log scale.",
    )
    return _save(fig, media, "03-lifecycle-wall-vs-cpu")


STAGE_PARTS = [
    ("prepare_us_p50", "Decode + preprocess"),
    ("wait_us_p50", "Admitted to permit work"),
    ("run_us_p50", "Permit work (forward; decode on detect/stt)"),
    ("outside", "Outside logged stages: HTTP, auth, parse, respond"),
]


def _stages(media: Path, stages: list[dict[str, Any]], names: dict[str, str]) -> list[str]:
    rows = []
    for stage in stages:
        wall_us = stage["wall_ms_p50"] * 1000
        parts = {key: float(stage.get(key) or 0) for key, _ in STAGE_PARTS[:3]}
        parts["outside"] = max(0.0, wall_us - sum(parts.values()))
        total = sum(parts.values()) or 1.0
        rows.append((stage, {k: v / total for k, v in parts.items()}, wall_us))
    height = 0.42 * len(rows) + 1.8
    fig, ax = plt.subplots(figsize=(10, height))
    for index, (_stage, shares, wall_us) in enumerate(rows):
        left = 0.0
        for slot, (key, label) in enumerate(STAGE_PARTS):
            width = shares[key]
            ax.barh(index, width, left=left, height=0.58, color=SERIES[slot], edgecolor=SURFACE, linewidth=2,
                    label=label if index == 0 else None)  # fmt: skip
            if width >= 0.09:
                ink = "#ffffff" if slot == 0 else TEXT
                ax.text(
                    left + width / 2,
                    index,
                    f"{width:.0%}",
                    ha="center",
                    va="center",
                    fontsize=7.5,
                    color=ink,
                )
            left += width
        ax.text(1.01, index, _ms(round(wall_us / 1000, 3)), va="center", fontsize=7.5, color=TEXT_2)
    ax.set_yticks(
        range(len(rows)),
        [_short(f"{s['eval_id']}  {names.get(s['eval_id'], s['route'])}") for s, _, _ in rows],
        fontsize=7.5,
    )
    ax.set_xlim(0, 1.09)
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
    fig.subplots_adjust(left=0.40, right=0.94, top=1 - 0.8 / height, bottom=0.75 / height)
    _title(
        fig,
        "Where an inference request spends its time",
        "Share of client p50 wall time per stage (engine debug-log run). Number at right = p50 wall.\n"
        "On /infer the forward runs before the permit step, so its wait covers parse + forward and its permit work is response encoding.",
    )
    return _save(fig, media, "04-inference-stage-shares")


def _small_multiples(media: Path, name: str, rows: list[dict[str, Any]], key: str, title: str,
                     subtitle: str, fmt: Any, logy: bool = False) -> list[str]:  # fmt: skip
    groups: dict[str, list[dict[str, Any]]] = {}
    for row in rows:
        groups.setdefault(f"{row['eval_id']}  {row['name']}", []).append(row)
    columns = 4
    lines = (len(groups) + columns - 1) // columns
    fig, axes = plt.subplots(lines, columns, figsize=(12, 2.5 * lines + 0.9), squeeze=False)
    for ax, (label, series) in zip(axes.flat, groups.items(), strict=False):
        series.sort(key=lambda r: r["clients"])
        xs, ys = [r["clients"] for r in series], [r[key] for r in series]
        ax.plot(
            xs,
            ys,
            color=SERIES[0],
            marker="o",
            markersize=4.5,
            markeredgecolor=SURFACE,
            markeredgewidth=1.5,
        )
        # A level that closed above the host load limit is drawn hollow: shown, but not a valid measurement.
        bad = [(x, y) for x, y, r in zip(xs, ys, series, strict=True) if not r.get("valid", True)]
        if bad:
            ax.plot(*zip(*bad, strict=True), linestyle="none", marker="o", markersize=6, markerfacecolor=SURFACE,
                    markeredgecolor=SERIES[0], markeredgewidth=1.5)  # fmt: skip
        ax.set_xscale("log", base=2)
        ax.set_xticks(xs, [str(x) for x in xs], fontsize=7)
        ax.xaxis.set_minor_formatter(NullFormatter())
        if logy:
            ax.set_yscale("log")
            _log_ticks(ax.yaxis)
        ax.yaxis.set_major_formatter(FuncFormatter(fmt))
        ax.yaxis.set_minor_formatter(NullFormatter())
        ax.tick_params(axis="y", labelsize=7, labelcolor=TEXT_2)
        ax.set_title(label, fontsize=8, loc="left")
        peak = max(range(len(ys)), key=lambda i: ys[i])
        ax.annotate(fmt(ys[peak]), (xs[peak], ys[peak]), textcoords="offset points", xytext=(0, 6),
                    ha="center", fontsize=7, color=TEXT)  # fmt: skip
        ax.margins(y=0.2)
        for side in ("top", "right"):
            ax.spines[side].set_visible(False)
        ax.grid(axis="x", visible=False)
    for ax in list(axes.flat)[len(groups) :]:
        ax.set_visible(False)
    fig.supxlabel("Concurrent clients (log2)", fontsize=8, color=TEXT_2)
    fig.subplots_adjust(
        left=0.06,
        right=0.98,
        top=1 - 0.85 / fig.get_figheight(),
        bottom=0.11,
        hspace=0.55,
        wspace=0.28,
    )
    _title(fig, title, subtitle)
    return _save(fig, media, name)


def _input_size(media: Path, rows: list[dict[str, Any]]) -> list[str]:
    sweeps: dict[str, list[dict[str, Any]]] = {}
    for row in rows:
        sweeps.setdefault(row["sweep"], []).append(row)
    columns = 3
    lines = (len(sweeps) + columns - 1) // columns
    fig, axes = plt.subplots(lines, columns, figsize=(12, 2.9 * lines + 1.0), squeeze=False)
    for ax, (sweep, steps) in zip(axes.flat, sweeps.items(), strict=False):
        # A step the engine refused (a non-2xx status) measured the rejection, not the work.
        steps = [s for s in steps if all(str(code).startswith("2") for code in s["statuses"])]
        xs = [s["size"] for s in steps]
        ax.plot(xs, [s["wall_ms_p50"] for s in steps], color=SERIES[0], marker="o", markersize=4.5,
                markeredgecolor=SURFACE, markeredgewidth=1.5, label="Wall p50")  # fmt: skip
        ax.plot(xs, [s["cpu_ms_per_op"] for s in steps], color=SERIES[1], marker="o", markersize=4.5,
                markeredgecolor=SURFACE, markeredgewidth=1.5, label="Engine CPU / op")  # fmt: skip
        ax.set_xscale("log")
        ax.set_yscale("log")
        _log_ticks(ax.yaxis)
        ax.yaxis.set_major_formatter(FuncFormatter(_ms))
        ax.yaxis.set_minor_formatter(NullFormatter())
        ax.xaxis.set_minor_formatter(NullFormatter())
        ax.set_xticks(xs, [s["name"] for s in steps], fontsize=6.5, rotation=30, ha="right")
        ax.tick_params(axis="y", labelsize=7, labelcolor=TEXT_2)
        ax.set_title(sweep, fontsize=8, loc="left")
        ax.margins(x=0.08, y=0.25)
        for side in ("top", "right"):
            ax.spines[side].set_visible(False)
    for ax in list(axes.flat)[len(sweeps) :]:
        ax.set_visible(False)
    handles, labels = axes.flat[0].get_legend_handles_labels()
    fig.legend(
        handles,
        labels,
        loc="upper right",
        ncol=2,
        fontsize=8,
        bbox_to_anchor=(0.99, 1 - 0.3 / fig.get_figheight()),
    )
    fig.subplots_adjust(
        left=0.06,
        right=0.98,
        top=1 - 0.95 / fig.get_figheight(),
        bottom=0.12,
        hspace=0.75,
        wspace=0.25,
    )
    _title(
        fig,
        "Scaling with input size (1 client)",
        "Wall p50 and engine CPU per request as the input grows. Log-log: a slope of 1 is linear growth.",
    )
    return _save(fig, media, "09-scaling-input-size")


def build(out: Path) -> list[str]:
    media = out / "media"
    media.mkdir(exist_ok=True)
    results = json.loads((out / "results.json").read_text())
    processes = results["processes"]
    names = {r["process_id"]: r["name"] for r in processes}
    written: list[str] = []
    timed = [r for r in processes if r["process_id"] != "E02"]
    written += _ranked_bars(
        media,
        "01-wall-time-per-process",
        timed,
        "wall_ms_p50",
        "Wall time per process",
        "Client round trip, p50, one client. Log scale.",
        "Wall time p50",
    )
    written += _ranked_bars(
        media,
        "02-engine-cpu-per-process",
        timed,
        "cpu_ms_per_op",
        "Engine CPU per process",
        "Engine user + system CPU time per operation. Log scale.",
        "CPU per operation",
    )
    written += _lifecycle(media, processes)
    written += _stages(media, results["stages"], names)
    scaling_path = out / "scaling.json"
    if scaling_path.exists():
        scaling = json.loads(scaling_path.read_text())
        load = scaling["meta"].get("load_avg_at_start", [0])[0]
        conc = scaling["concurrency"]
        cpus = scaling["meta"].get("logical_cpus", 10)
        note = f" Host load at start {load:.0f} on {cpus} CPUs."
        if any(not row.get("valid", True) for row in conc):
            note += " Hollow = other processes used more than 2 cores during that level (invalid)."
        written += _small_multiples(
            media,
            "05-scaling-throughput",
            conc,
            "rps",
            "Throughput vs concurrent clients",
            "Requests per second (oha closed loop)." + note,
            lambda v, _=None: f"{v:,.0f}" if v >= 10 else f"{v:,.1f}",
        )
        written += _small_multiples(
            media,
            "06-scaling-latency-p95",
            conc,
            "p95_ms",
            "p95 latency vs concurrent clients",
            "Client p95 latency; log scale." + note,
            _ms,
            logy=True,
        )
        written += _small_multiples(
            media,
            "07-scaling-engine-cores",
            conc,
            "engine_cores",
            "Engine CPU vs concurrent clients",
            "Cores the engine kept busy during the window (1.0 = one core)." + note,
            lambda v, _=None: f"{v:.1f}",
        )
        written += _small_multiples(
            media,
            "08-scaling-memory",
            conc,
            "rss_peak_mib",
            "Engine memory vs concurrent clients",
            "Peak resident memory (MiB) during the window." + note,
            lambda v, _=None: f"{v:,.0f} MiB",
        )
        written += _input_size(media, scaling["input_size"])
    return written


if __name__ == "__main__":
    for name in build(Path(sys.argv[1])):
        emit(name)
