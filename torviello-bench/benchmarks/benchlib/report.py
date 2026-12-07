# Copyright (c) 2026 Torviello.
"""Turn the campaign state into results.json (schema torviello.bench.compete/1)."""

from __future__ import annotations

import json
import os
from pathlib import Path
from typing import Any

from benchlib import campaign
from benchlib.claims import lint
from benchlib.measure import footprint_bytes
from benchlib.paths import REPO_ROOT
from benchlib.stats import BeatRule, beat_verdict, median
from benchlib.workloads import WORKLOADS

PUBLIC_ID = {"engine": "torviello", "raw-torch": "torch-raw", "raw-ort": "ort-raw"}
SUBJECT = "engine"  # the open-routes row; engine-auth is an extra row, never in verdicts
CONCURRENCIES = (1, 2)
FLOORS = {
    "raw-torch": ("Raw PyTorch (no server)", "rival (in-process floor)"),
    "raw-ort": ("Raw ONNX Runtime (no server)", "rival (in-process floor)"),
}
LIMITS = [
    "One computer only (this Mac, LOCAL-ONLY): the numbers rank the contenders on this "
    "host and are not a promise for other hardware.",
    "Every contender gets the same 2-core compute budget and 4 GiB of memory for its "
    "model work; the web front-ends of the rival servers (for example TorchServe's "
    "Java front end) run outside it.",
    "Rivals ran open routes; the engine normally also checks a login token on every request. "
    "That extra cost is shown in a separate row and never used for the verdicts.",
    "Each rival was tuned over the same small set of worker and thread settings; a rival "
    "tuned further by its own experts might do better.",
    "The engine was run with a 2-second wait for a free permit, like its rivals queue; "
    "its default is to answer 429 at once, which is the safer setting for a public server.",
    "Memory is summed over the contender's process tree, so servers that fork workers are "
    "counted slightly high.",
]


def _pid(cid: str) -> str:
    return PUBLIC_ID.get(cid, cid)


def _artifact_mb(cid: str) -> float:
    app = {
        "fastapi-torch": "fastapi_app", "fastapi-ort": "fastapi_app", "litserve": "litserve_app",
        "bentoml": "bentoml_app", "torchserve": "torchserve_app",
    }  # fmt: skip
    base = REPO_ROOT / "torviello-bench/benchmarks/contenders"
    if cid.startswith("engine"):
        libtorch = Path(os.environ.get("LIBTORCH", Path.home() / ".cache/torviello/libtorch/torch"))
        paths = [REPO_ROOT / "target/release/torviello-engine", libtorch / "lib"]
    elif cid in app:
        paths = [base / app[cid] / ".venv"]
    else:
        paths = [base / "_shared/.venv"]
    return round(footprint_bytes(paths) / 1e6, 1)


def _headline(verdicts: list[dict[str, Any]], names: dict[str, str]) -> str:
    beat = [v for v in verdicts if v["beat"]]
    if not verdicts:
        return "No cell finished with a valid result, so there is nothing to report."
    if not beat:
        return (
            f"The engine did not beat the fastest rival in any of the {len(verdicts)} tests on "
            "this computer. The numbers are shown as measured."
        )
    best = max(beat, key=lambda v: v["ratio"])
    return (
        f"On this computer the engine finished ahead of the fastest rival in {len(beat)} of "
        f"{len(verdicts)} tests; its best result was {best['ratio']:.2f}x the speed of "
        f"{names.get(best['fastest_rival'], best['fastest_rival'])}."
    )


def _cell(
    state: campaign.State, workload: str, cid: str, concurrency: int
) -> dict[str, Any] | None:
    runs = state.cells.get(campaign.cell_key(workload, cid, concurrency))
    if not runs:
        return None
    parity = state.parity.get(f"{workload}|{cid}", {"verdict": "pass", "max_abs_diff": 0.0})
    group = state.group.get(f"{workload}|{cid}", {})
    summary = campaign.summarize(runs)
    return {
        "workload": workload.split("-", 1)[1],
        "contender": _pid(cid),
        "concurrency": concurrency,
        "runs": summary["runs"],
        "median": summary["median"],
        "min_rps": summary["min_rps"],
        "max_rps": summary["max_rps"],
        "rss_peak_mb": summary["rss_peak_mb"],
        "rss_idle_mb": round(group.get("idle_rss_bytes", 0) / 1e6, 1),
        "cold_start_ms": round(group.get("ready_ms", 0.0), 1),
        "artifact_mb": _artifact_mb(cid),
        "parity": {
            "verdict": parity["verdict"],
            "max_abs_diff": parity.get("max_abs_diff", 0.0),
            "top1_agree": 1 if parity.get("top1_agree", True) else 0,
        },
    }


def limits_for(state: Any, host_rows: list[dict[str, Any]]) -> list[str]:
    """The limits the page must show, including the ones that depend on how the run went."""
    limits = list(LIMITS)
    if state.burn_in:
        limits.append(
            "A first full round was run and thrown away before the five measured rounds, because "
            "the first round of an earlier campaign ran slow for every contender; it is kept in "
            "the raw results and never counted."
        )
    if any(h.get("power") == "battery" for h in host_rows):
        limits.append(
            "The Mac ran on battery power, not plugged in (owner choice); a laptop on battery "
            "can slow itself down, which affects every contender alike."
        )
    return limits


def build(out: Path, by_id: dict, rivals: list[str], factories: dict, host: dict) -> dict[str, Any]:
    state = campaign.State.load(out / "state.json")
    lock = json.loads((out / "versions.lock.json").read_text(encoding="utf-8"))
    faults = json.loads((out / "faults.json").read_text(encoding="utf-8"))
    ids = sorted({key.split("|")[1] for key in state.cells})
    contenders = []
    for cid in ids:
        if cid in FLOORS:
            name, role = FLOORS[cid]
            version, kind = (
                lock["contenders"].get(cid, "pinned in versions.lock.json"),
                "runtime",
            )
        else:
            factory = factories[cid]()
            name, role, kind = factory.name, factory.role, "server"
            version = lock["contenders"][cid]
        rejected = [
            k for k, v in state.parity.items() if k.endswith(f"|{cid}") and v["verdict"] != "pass"
        ]
        reason = (
            f"parity rejected on {', '.join(k.split('|')[0] for k in rejected)}"
            if rejected
            else None
        )
        role = {"subject": "engine", "extra": "extra (login on)"}.get(role, role)
        contenders.append({
            "id": _pid(cid), "name": name, "kind": kind, "version": str(version), "role": role,
            "excluded": {"reason": reason} if reason else None,
        })  # fmt: skip
    cells = [
        cell
        for workload in WORKLOADS
        for cid in ids
        for concurrency in CONCURRENCIES
        if (cell := _cell(state, workload.id, cid, concurrency))
    ]
    raw = campaign.verdicts(
        state, WORKLOADS, [r for r in rivals if r in ids], SUBJECT, CONCURRENCIES
    )
    verdicts = [
        {
            **v,
            "workload": v["workload"].split("-", 1)[1],
            "fastest_rival": _pid(v["fastest_rival"]),
        }
        for v in raw
    ]
    names = {c["id"]: c["name"] for c in contenders}
    host_rows = state.hosts or [{}]
    limits = limits_for(state, host_rows)
    result = {
        "schema": "torviello.bench.compete/1",
        "date": lock["date"],
        "label": "LOCAL-ONLY",
        "host": {
            "chip": host["chip"], "cores": host["cores"],
            "os": host["os"], "ram_gb": host["ram_gb"],
            "power": host_rows[0].get("power", "ac"),
            "load1_before": median([float(h.get("load1", 0.0)) for h in host_rows]),
        },
        "protocol": {
            "runs": len(state.hosts), "warmup_s": campaign.Protocol.warmup_s,
            "measure_s": campaign.Protocol.measure_s,
            "concurrencies": list(CONCURRENCIES), "budget_cores": 2, "precision": "fp32",
            "batch": 1, "load_generator": lock["load_generator"],
        },
        "contenders": contenders,
        "workloads": [
            {"id": w.id.split("-", 1)[1], "route": f"POST {w.route}", "model_id": w.model_id,
             "title": w.title, "plain": w.plain}
            for w in WORKLOADS
        ],
        "cells": cells,
        "verdicts": verdicts,
        "faults": faults,
        "summary": {
            "cells_beat": sum(1 for v in verdicts if v["beat"]),
            "cells_total": len(verdicts),
            "headline_plain": _headline(verdicts, names),
            "limits": limits,
        },
    }  # fmt: skip
    findings = lint(result["summary"]["headline_plain"] + "\n" + "\n".join(limits), result)
    if findings:
        raise SystemExit("claim lint failed:\n" + "\n".join(findings))
    return result


# --- lever verdicts (ticket 0065, plan 2026-12-07-engine-throughput-round-2.md) -----------
KEEP_RULE = BeatRule(margin=1.03, alpha=0.05)  # T_KEEP; the beat test itself is unchanged
T_P99 = 1.03  # p99 must not be worse than this multiple of the plain engine
T_REGRESS = 0.97
RESNET = "w2-classify-resnet18"
# arm -> cells that decide KEEP (None: any cell); other cells only get the regression rule
BOTH = ((RESNET, 1), (RESNET, 2))
KEEP_CELLS = {
    "engine-prep": ((RESNET, 2),),
    "engine-omp": BOTH,
    "engine-layout": BOTH,
    "engine-freeze": BOTH,
    "engine-onnx": BOTH,
    "engine-batch": ((RESNET, 2),),  # lane B, decided on c=2 like engine-prep
}
LANE = {"engine-batch": "B"}
# Plan lines the protocol (c=1,2 only) cannot measure; reported as such, never invented.
UNMEASURED = {
    "engine-batch": (
        "M7 (L6 c=8 >= 1.20x the engine c=8 median): UNMEASURED, the protocol has c=1,2 only",
        "S3 (L6 c=8 >= 1.50x, c=32 >= 1.60x): UNMEASURED, the protocol has c=1,2 only",
    )
}
# absolute minimum pass lines (M1-M3) and stretch lines (S1) of lever L8: (id, cell, metric, bound)
MINIMUM = {
    "engine-prep": (
        ("M1", (RESNET, 2), "rps", 119.3), ("M2", (RESNET, 2), "p99_ms", 23.3),
        ("M3-rps", (RESNET, 1), "rps", 85.3), ("M3-p99", (RESNET, 1), "p99_ms", 13.0),
    )
}  # fmt: skip
STRETCH = {
    "engine-prep": (
        ("S1-c2-rps", (RESNET, 2), "rps", 127.0), ("S1-c2-p99", (RESNET, 2), "p99_ms", 21.0),
        ("S1-c1-rps", (RESNET, 1), "rps", 90.0), ("S1-c1-p99", (RESNET, 1), "p99_ms", 11.5),
    )
}  # fmt: skip


def _median(state: campaign.State, workload: str, cid: str, c: int, metric: str) -> float | None:
    runs = state.cells.get(campaign.cell_key(workload, cid, c))
    return round(median([r[metric] for r in runs]), 3) if runs else None


def _lines(state: campaign.State, arm: str, spec: tuple, passed_key: str) -> list[dict[str, Any]]:
    out = []
    for line_id, (workload, c), metric, bound in spec:
        got = _median(state, workload, arm, c, metric)
        ok = got is not None and (got >= bound if metric == "rps" else got <= bound)
        out.append({"id": line_id, "cell": f"{workload} c={c}", "metric": metric, "line": bound,
                    "measured": got, passed_key: ok})  # fmt: skip
    return out


def _lever_cell(state: campaign.State, arm: str, base: str, workload: str, c: int) -> dict | None:
    mine = state.cells.get(campaign.cell_key(workload, arm, c))
    ref = state.cells.get(campaign.cell_key(workload, base, c))
    if not mine or not ref:
        return None
    # beat_verdict's p99 clause is "arm <= rival"; scaling the reference by T_P99 makes it "not
    # worse than 3 percent" without touching the rule.
    verdict = beat_verdict(
        [r["rps"] for r in mine], [r["rps"] for r in ref],
        [r["p99_ms"] for r in mine], [r["p99_ms"] * T_P99 for r in ref], KEEP_RULE,
    )  # fmt: skip
    p99_ratio = median([r["p99_ms"] for r in mine]) / median([r["p99_ms"] for r in ref])
    regress = verdict.ratio < T_REGRESS or p99_ratio > T_P99
    label = "KEEP" if verdict.beat else "REVERT" if regress else "INCONCLUSIVE"
    return {"workload": workload, "concurrency": c, "ratio": round(verdict.ratio, 3),
            "p_value": round(verdict.p_value, 4), "p99_ratio": round(p99_ratio, 3),
            "arm_rps": _median(state, workload, arm, c, "rps"),
            "base_rps": _median(state, workload, base, c, "rps"), "label": label}  # fmt: skip


def lever_verdicts(
    state: campaign.State,
    workloads: list[str],
    arms: list[str],
    base: str = SUBJECT,
    concurrencies: tuple[int, ...] = CONCURRENCIES,
) -> dict[str, Any]:
    """KEEP / REVERT / INCONCLUSIVE / REJECTED per lever arm against the plain engine."""
    levers: dict[str, Any] = {}
    for arm in arms:
        cells = [
            cell
            for w in workloads
            for c in concurrencies
            if (cell := _lever_cell(state, arm, base, w, c))
        ]
        rejected = sorted(
            w for w in workloads if state.parity.get(f"{w}|{arm}", {}).get("verdict") == "reject"
        )
        reasons: list[str] = []
        minimum = _lines(state, arm, MINIMUM.get(arm, ()), "passed")
        targets = KEEP_CELLS.get(arm)
        keepers = [
            c for c in cells
            if c["label"] == "KEEP"
            and (targets is None or (c["workload"], c["concurrency"]) in targets)
        ]  # fmt: skip
        if rejected:
            verdict = "REJECTED"
            reasons.append(f"parity rejected on {', '.join(rejected)}: speed is not considered")
        elif any(c["label"] == "REVERT" for c in cells):
            verdict = "REVERT"
            reasons += [
                f"{c['workload']} c={c['concurrency']} regressed "
                f"(ratio {c['ratio']}, p99 x{c['p99_ratio']})"
                for c in cells
                if c["label"] == "REVERT"
            ]
        elif not keepers:
            verdict = "INCONCLUSIVE"
            reasons.append("no deciding cell reached 1.03x with p < 0.05 and p99 within 1.03x")
        elif not all(m["passed"] for m in minimum):
            verdict = "INCONCLUSIVE"
            missed = [m["id"] for m in minimum if not m["passed"]]
            reasons.append(f"absolute minimum line missed ({', '.join(missed)}): run is void")
        else:
            verdict = "KEEP"
        levers[arm] = {
            "verdict": verdict, "reasons": reasons, "cells": cells,
            **({"lane": LANE[arm]} if arm in LANE else {}),
            **({"unmeasured": list(UNMEASURED[arm])} if arm in UNMEASURED else {}),
            "minimum_lines": minimum,
            "stretch_lines": [
                {**s, "status": "ACHIEVED" if s.pop("achieved") else "NOT ACHIEVED"}
                if s["measured"] is not None
                else {**s, "status": "NOT MEASURED"}
                for s in _lines(state, arm, STRETCH.get(arm, ()), "achieved")
            ],
        }  # fmt: skip
    return {
        "thresholds": {"t_keep": KEEP_RULE.margin, "alpha": KEEP_RULE.alpha,
                       "t_p99": T_P99, "t_regress": T_REGRESS},
        "base": base,
        "levers": levers,
    }  # fmt: skip


def lever_markdown(result: dict[str, Any]) -> str:
    t = result["thresholds"]
    lines = [
        "## Lever verdicts", "",
        f"Each arm vs `{result['base']}` in the same interleaved campaign: KEEP needs median ratio "
        f">= {t['t_keep']}, p < {t['alpha']}, p99 <= {t['t_p99']}x; a ratio below {t['t_regress']} "
        "or p99 above the limit is REVERT. Parity failure is REJECTED whatever the speed.", "",
    ]  # fmt: skip
    for arm, lever in result["levers"].items():
        lane = f" (lane {lever['lane']})" if "lane" in lever else ""
        lines += [f"### {arm}{lane}: {lever['verdict']}", ""]
        lines += [f"- {reason}" for reason in lever["reasons"]]
        lines += ["", "| cell | ratio | p | p99 ratio | arm rps | engine rps | label |",
                  "|---|---|---|---|---|---|---|"]  # fmt: skip
        lines += [
            f"| {c['workload']} c={c['concurrency']} | {c['ratio']} | {c['p_value']} | "
            f"{c['p99_ratio']} | {c['arm_rps']} | {c['base_rps']} | {c['label']} |"
            for c in lever["cells"]
        ]
        for title, key, flag in (("Minimum pass lines", "minimum_lines", None),
                                 ("Stretch lines", "stretch_lines", "status")):  # fmt: skip
            if lever[key]:
                lines += ["", f"{title}:", ""]
                lines += [
                    f"- {m['id']} {m['cell']} {m['metric']}: line {m['line']}, measured "
                    f"{m['measured']}: {m['status'] if flag else 'PASS' if m['passed'] else 'FAIL'}"
                    for m in lever[key]
                ]
        if lever.get("unmeasured"):
            lines += ["", "Not measured:", "", *[f"- {u}" for u in lever["unmeasured"]]]
        lines.append("")
    return "\n".join(lines)


def write_lever_report(out: Path, result: dict[str, Any]) -> None:
    """Write lever-verdicts.json and (re)place the lever section of summary.md."""
    (out / "lever-verdicts.json").write_text(json.dumps(result, indent=2), encoding="utf-8")
    path = out / "summary.md"
    text = path.read_text(encoding="utf-8") if path.exists() else "# Summary\n"
    head = text.split("## Lever verdicts")[0].rstrip()
    path.write_text(head + "\n\n" + lever_markdown(result), encoding="utf-8")
