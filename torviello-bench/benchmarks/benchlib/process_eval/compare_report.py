# Copyright (c) 2026 Torviello.
"""Old-vs-new comparison report of an interleaved evaluation, in Markdown.

  python -m benchlib.process_eval.compare_report <proof dir> --title "<title>" [--head <head.md>] [--out <name>.md]

Reads `<dir>/after/old-*`, `<dir>/after/new-*` (results.json) and, when present, `<dir>/after/scaling-old` and
`<dir>/after/scaling-new` (scaling.json). Writes `<dir>/<out>` (default `results.md`) with: the hand-written head
(weak-point verdicts, warnings) verbatim, the method, the charts from `compare_charts`, every process old vs new
with its interleaved outcome, the concurrency and input-size sweeps old vs new, and the evidence files.
Outcomes come from `compare.interleaved`: a row is faster or slower only when every run is separated.
"""

from __future__ import annotations

import argparse
import json
from collections import Counter
from pathlib import Path
from typing import Any

from benchlib.process_eval import compare
from benchlib.process_eval.console import emit

CHARTS = (
    ("10-change-per-process", "Change per process, new / old"),
    ("01-wall-time-per-process", "Wall time per process, old vs new"),
    ("02-engine-cpu-per-process", "Engine CPU per process, old vs new"),
    ("03-lifecycle-wall-vs-cpu", "Lifecycle wall and CPU, old vs new"),
    ("04-inference-stage-shares", "Inference stage shares, old vs new"),
    ("05-scaling-throughput", "Throughput vs concurrent clients, old vs new"),
    ("06-scaling-latency-p95", "p95 latency vs concurrent clients, old vs new"),
    ("07-scaling-engine-cores", "Engine CPU vs concurrent clients, old vs new"),
    ("08-scaling-memory", "Engine memory vs concurrent clients, old vs new"),
    ("09-scaling-input-size", "Scaling with input size, old vs new"),
)
OUTCOME = {"faster": "**faster**", "slower": "**SLOWER**", "overlap": "overlap"}


def num(value: float | None) -> str:
    if value is None:
        return "—"
    size = abs(value)
    if size >= 100:
        return f"{value:,.0f}"
    if size >= 10:
        return f"{value:,.1f}"
    return f"{value:.2f}" if size >= 1 else f"{value:.3f}"


def pct(old: float, new: float) -> str:
    return "—" if not old else f"{(new / old - 1) * 100:+.0f}%"


def statuses(histogram: dict[str, int]) -> str:
    return ", ".join(f"{code} ×{count}" for code, count in histogram.items())


def _load(path: Path) -> dict[str, Any]:
    return json.loads(path.read_text())


def render(folder: Path, title: str, head: str = "") -> str:  # noqa: C901  one flat writer: section order is the report order
    after = folder / "after"
    old_runs = [_load(p) for p in sorted(after.glob("old-*/results.json"))]
    new_runs = [_load(p) for p in sorted(after.glob("new-*/results.json"))]
    if not old_runs or not new_runs:
        raise SystemExit(f"{after}: need after/old-*/results.json and after/new-*/results.json")
    old_rows = [{r["process_id"]: r for r in run["processes"]} for run in old_runs]
    new_rows = [{r["process_id"]: r for r in run["processes"]} for run in new_runs]
    inter = {(r["process_id"], r["metric"]): r for r in compare.interleaved(old_rows, new_rows)}
    first_old, first_new = old_rows[0], new_rows[0]

    lines: list[str] = []
    w = lines.append
    w(f"# {title}\n")
    if head.strip():
        w(head.strip() + "\n")
    w("## Method\n")
    w("| | Old | New |\n|---|---|---|")
    w(f"| Binary sha256 | `{old_runs[0]['meta'].get('binary_sha256', '?')[:8]}` | "
      f"`{new_runs[0]['meta'].get('binary_sha256', '?')[:8]}` |")  # fmt: skip
    w(f"| Runs | {len(old_runs)} (`after/old-*`) | {len(new_runs)} (`after/new-*`) |")

    def loads(runs: list[dict]) -> str:
        return ", ".join(f"{r['meta'].get('load_avg_at_start', [0])[0]:.1f}" for r in runs)

    w(f"| Host load at each run's start | {loads(old_runs)} | {loads(new_runs)} |\n")
    w("Old and new ran alternately on the same host. Each value is the median of the runs. **faster** or "
      "**SLOWER** means every new run was beyond every old run; **overlap** means the runs overlap and no claim is "
      "made, whatever the medians say.\n")  # fmt: skip

    media = folder / "media"
    present = [(name, alt) for name, alt in CHARTS if (media / f"{name}.png").exists()]
    if present:
        w("## Charts\n")
        w("Old is grey and dashed, new is blue and solid. Marks on each process: **faster** (green), **SLOWER** "
          "(red), overlap (grey). Each scaling panel says whether new is higher or lower at every level, or mixed. "
          "Regenerate with `python -m benchlib.process_eval.compare_charts <this folder>`.\n")  # fmt: skip
        for name, alt in present:
            w(f"![{alt}](media/{name}.png)\n")

    w("## Every process, old vs new\n")
    w("Wall = client round trip p50. CPU = engine CPU per operation. RSS peak and statuses from the first run of "
      "each binary.\n")  # fmt: skip
    area = None
    for pid, row in first_new.items():
        if (pid, "wall_ms_p50") not in inter:
            continue
        if row["area"] != area:
            area = row["area"]
            w(f"\n### {area}\n")
            w("| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | "
              "RSS peak old → new (MiB) | Status old → new |")  # fmt: skip
            w("|---|---|---|---|---|---|---|---|---|")
        wall, cpu = inter[(pid, "wall_ms_p50")], inter[(pid, "cpu_ms_per_op")]
        before, now = statuses(first_old[pid]["statuses"]), statuses(row["statuses"])
        status = before if before == now else f"{before} → **{now}**"
        w(f"| {pid} | {row['name']} | {num(wall['old_median'])} → {num(wall['new_median'])} | "
          f"{pct(wall['old_median'], wall['new_median'])} | {num(cpu['old_median'])} → {num(cpu['new_median'])} | "
          f"{pct(cpu['old_median'], cpu['new_median'])} | {OUTCOME[wall['outcome']]} / {OUTCOME[cpu['outcome']]} | "
          f"{num(first_old[pid]['rss_peak_mib'])} → {num(row['rss_peak_mib'])} | {status} |")  # fmt: skip
    counts = {
        m: Counter(v["outcome"] for (_, metric), v in inter.items() if metric == m)
        for m in compare.METRICS
    }
    w(f"\n**Totals over {len({k[0] for k in inter})} processes.** "
      f"Wall: {counts['wall_ms_p50']['faster']} faster, {counts['wall_ms_p50']['slower']} slower, "
      f"{counts['wall_ms_p50']['overlap']} overlap. CPU: {counts['cpu_ms_per_op']['faster']} faster, "
      f"{counts['cpu_ms_per_op']['slower']} slower, {counts['cpu_ms_per_op']['overlap']} overlap.\n")  # fmt: skip

    s_old, s_new = after / "scaling-old" / "scaling.json", after / "scaling-new" / "scaling.json"
    if s_old.exists() and s_new.exists():
        a, b = _load(s_old), _load(s_new)
        w("## Scaling with concurrent clients, old vs new\n")
        w("One sweep per binary, so no outcome is claimed per level. ✓ marks a level where other processes stayed "
          "under the validity limit.\n")  # fmt: skip
        ko = {(r["eval_id"], r["clients"]): r for r in a["concurrency"]}
        kn = {(r["eval_id"], r["clients"]): r for r in b["concurrency"]}
        for eid in dict.fromkeys(r["eval_id"] for r in b["concurrency"]):
            levels = sorted(c for (e, c) in kn if e == eid and (e, c) in ko)
            if not levels:
                continue
            w(f"\n**{eid} {kn[(eid, levels[0])]['name']}**\n")
            w(
                "| Clients | req/s old → new | Δ | p95 ms old → new | CPU ms/request old → new | Δ CPU | Status new |"
            )
            w("|---|---|---|---|---|---|---|")
            for c in levels:
                x, y = ko[(eid, c)], kn[(eid, c)]

                def ok(r: dict) -> str:
                    return "✓" if r.get("valid", True) else ""

                w(f"| {c} | {num(x['rps'])}{ok(x)} → {num(y['rps'])}{ok(y)} | {pct(x['rps'], y['rps'])} | "
                  f"{num(x['p95_ms'])} → {num(y['p95_ms'])} | {num(x['cpu_ms_per_request'])} → "
                  f"{num(y['cpu_ms_per_request'])} | {pct(x['cpu_ms_per_request'], y['cpu_ms_per_request'])} | "
                  f"{statuses(y['statuses'])} |")  # fmt: skip
        w("\n## Scaling with input size, old vs new\n")
        w("One run per binary, so this shows direction, not proof.\n")
        w(
            "| Sweep | Step | Wall p50 old → new (ms) | Δ | CPU old → new (ms) | Δ CPU | Status new |"
        )
        w("|---|---|---|---|---|---|---|")
        steps = {(r["sweep"], r["size"]): r for r in a["input_size"]}
        for y in b["input_size"]:
            x = steps.get((y["sweep"], y["size"]))
            if x is None:
                continue
            w(f"| {y['sweep']} | {y['name']} | {num(x['wall_ms_p50'])} → {num(y['wall_ms_p50'])} | "
              f"{pct(x['wall_ms_p50'], y['wall_ms_p50'])} | {num(x['cpu_ms_per_op'])} → {num(y['cpu_ms_per_op'])} | "
              f"{pct(x['cpu_ms_per_op'], y['cpu_ms_per_op'])} | {statuses(y['statuses'])} |")  # fmt: skip
        w("")

    w("## Evidence\n")
    w("| Path | Contents |\n|---|---|")
    w("| `after/old-*`, `after/new-*` | The interleaved runs behind every table above |")
    if s_old.exists():
        w("| `after/scaling-old`, `after/scaling-new` | The scaling sweeps |")
    if (folder / "proof-log.md").exists():
        w("| `proof-log.md` | The chronological proof record |")
    return "\n".join(lines) + "\n"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="compare_report")
    parser.add_argument("folder", type=Path)
    parser.add_argument("--title", required=True)
    parser.add_argument(
        "--head", type=Path, help="hand-written Markdown placed under the title, verbatim"
    )
    parser.add_argument("--out", default="results.md")
    args = parser.parse_args(argv)
    head = args.head.read_text() if args.head else ""
    (args.folder / args.out).write_text(render(args.folder, args.title, head))
    emit(args.folder / args.out)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
