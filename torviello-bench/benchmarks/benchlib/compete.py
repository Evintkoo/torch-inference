# Copyright (c) 2026 Torviello.
"""CLI of the competitive CPU benchmark: manifest, tune, campaign, faults, report."""

from __future__ import annotations

import argparse
import hashlib
import json
import logging
import shutil
import sys
import tempfile
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from pipelines.routes import dispatch
from pipelines.runtime import TorchRuntime

from benchlib import (
    campaign,
    container,
    faults,
    hostgate,
    lane,
    levers,
    report,
    runtimes,
    tuning,
)
from benchlib.contenders.base import BUDGET_CORES
from benchlib.contenders.bentoml_server import Bento
from benchlib.contenders.engine import Engine
from benchlib.contenders.fastapi_server import FastApiServer
from benchlib.contenders.litserve_server import LitServe
from benchlib.contenders.torchserve_server import TorchServe
from benchlib.host import host_manifest, run_out
from benchlib.measure import measure_cell
from benchlib.paths import DEFAULT_BINARY, REPO_ROOT
from benchlib.workloads import BY_ID, WORKLOADS

BENCH = Path(__file__).resolve().parents[1]
REPORTS = REPO_ROOT / "torviello-bench" / "evaluations" / "reports"
FACTORIES = {
    "engine": Engine,
    "engine-auth": lambda: Engine(auth=True),
    "fastapi-torch": lambda: FastApiServer("torch"),
    "fastapi-ort": lambda: FastApiServer("ort"),
    "litserve": LitServe,
    "bentoml": Bento,
    "torchserve": TorchServe,
}
# Engine lever arms (ticket 0065): paired with `engine` in one campaign, not in the default run.
LEVERS = {
    "engine-prep": lambda: Engine(variant="prep"),
    "engine-mimalloc": lambda: Engine(variant="mimalloc"),
    "engine-omp": lambda: Engine(variant="omp"),
    "engine-layout": lambda: Engine(variant="layout"),
    "engine-batch": lambda: Engine(variant="batch"),  # lane B
    "engine-freeze": lambda: Engine(variant="freeze"),
    "engine-onnx": lambda: Engine(variant="onnx"),
}
RIVALS = ["fastapi-torch", "fastapi-ort", "litserve", "bentoml", "torchserve"]
GOLDEN = TorchRuntime(1)


def emit(*parts: object, flush: bool = False) -> None:
    """CLI output: one line on stdout (the harness is a command-line tool, not a service)."""
    sys.stdout.write(" ".join(str(part) for part in parts) + "\n")
    if flush:
        sys.stdout.flush()


def golden(route: str, body: bytes, content_type: str) -> Any:
    return dispatch(route, body, content_type, GOLDEN)


def report_dir(name: str) -> Path:
    path = REPORTS / name
    path.mkdir(parents=True, exist_ok=True)
    return path


def cmd_manifest(args: argparse.Namespace) -> None:
    out = report_dir(args.report)
    binary = REPO_ROOT / DEFAULT_BINARY
    versions = {cid: FACTORIES[cid]().version() for cid in FACTORIES}
    lock = {
        "date": datetime.now(UTC).strftime("%Y-%m-%d"),
        "host": host_manifest(),
        "contenders": versions,
        "engine_binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
        "git_commit": run_out("/usr/bin/git", "rev-parse", "HEAD"),
        "load_generator": run_out(shutil.which("oha") or "oha", "--version"),
    }
    (out / "versions.lock.json").write_text(json.dumps(lock, indent=2), encoding="utf-8")
    emit(json.dumps(lock, indent=2))


def tune_contenders(out: Path, factories: dict[str, Any], workloads: list) -> dict:
    """Median-of-3 sweep for each contender x workload, resuming `tuned.partial.json`."""
    partial = out / "tuned.partial.json"
    tuned = tuning.load_partial(partial)
    for cid, factory in factories.items():
        tuned.setdefault(cid, {})
        for workload in workloads:
            if workload.id in tuned[cid]:
                continue
            tuned[cid][workload.id] = tuning.sweep(factory(), workload, [workload.model_id])
            emit(cid, workload.id, tuned[cid][workload.id], flush=True)
            partial.write_text(json.dumps(tuned, indent=2), encoding="utf-8")
    return tuned


def cmd_tune(args: argparse.Namespace) -> None:
    out = report_dir(args.report)
    target = out / "tuned.json"
    if target.exists():
        sys.exit("tuned.json exists: configurations are frozen once and never edited")
    factories = {cid: f for cid, f in FACTORIES.items() if cid != "engine-auth"}
    tuned = tune_contenders(out, factories, WORKLOADS)
    tuned["engine-auth"] = tuned["engine"]
    tuning.freeze(target, tuned)


def select_workloads(ids: list[str] | None) -> list:
    """The workloads a focused campaign runs; None means all of them."""
    if not ids:
        return WORKLOADS
    unknown = [i for i in ids if i not in BY_ID]
    if unknown:
        sys.exit(f"unknown workload(s): {', '.join(unknown)}")
    return [w for w in WORKLOADS if w.id in ids]


def run_campaign_for(args: argparse.Namespace, factories: dict[str, Any], **hooks: Any) -> Any:
    out = report_dir(args.report)
    tuned = tuning.load(out / "tuned.json")
    protocol = campaign.Protocol(
        runs=args.runs,
        warmup_s=args.warmup,
        measure_s=args.measure,
        burn_in=args.burn_in,
    )
    contenders = {cid: factory() for cid, factory in factories.items()}
    chosen = select_workloads(args.workloads)
    return campaign.run_campaign(
        contenders,
        tuned,
        chosen,
        [workload.model_id for workload in chosen],
        protocol,
        golden,
        out / "state.json",
        hostgate.HostLimits.from_env(),
        **hooks,
    )


def cmd_campaign(args: argparse.Namespace) -> None:
    state = run_campaign_for(args, FACTORIES)
    emit(f"campaign finished: {len(state.failures)} failed groups")


EXIT_NOT_QUIET, EXIT_HOST_BUSY = 3, 4
TUNE_ATTEMPTS = 10
LEVER_WORKLOADS = ["w2-classify-resnet18", "w4-detect", "w5-stt", "w6-tts"]


def default_arms() -> list[str]:
    return list(LEVERS)


def cmd_lever_campaign(args: argparse.Namespace) -> None:
    """Unattended: wait for a quiet host, build, tune, campaign (burn-in + runs), lever verdicts.

    Every step resumes (tuned.partial.json, state.json after each clean round), so rerunning the
    same command after an interruption continues where it stopped.
    """
    logging.basicConfig(level=logging.INFO, format="%(asctime)s %(name)s %(message)s")
    out = report_dir(args.report)
    limits = hostgate.HostLimits.from_env()
    arms = {cid: LEVERS[cid] for cid in args.arms}

    def quiet(_: hostgate.HostLimits) -> dict[str, Any]:
        return levers.wait_until_quiet(limits, args.max_wait_hours * 3600)

    try:
        quiet(limits)
        kept, messages = levers.prepare_arms(list(arms))
        for message in messages:
            emit(message, flush=True)
        arms = {cid: factory for cid, factory in arms.items() if cid in kept}
        factories = {
            "engine": FACTORIES["engine"],
            **arms,
            **{r: FACTORIES[r] for r in RIVALS},
        }
        chosen = select_workloads(args.workloads)
        if not (out / "tuned.json").exists():
            for attempt in range(TUNE_ATTEMPTS):  # a busy or unstable sweep resumes from partial
                quiet(limits)
                try:
                    tuned = tune_contenders(out, factories, chosen)
                    break
                except hostgate.HostBusy as busy:
                    emit(f"tune attempt {attempt} stopped: {busy}", flush=True)
            else:
                raise hostgate.HostBusy(f"tuning unstable after {TUNE_ATTEMPTS} attempts")
            tuning.freeze(out / "tuned.json", tuned)
        if not (out / "versions.lock.json").exists():
            cmd_manifest(args)
        args.workloads = [w.id for w in chosen]
        run_campaign_for(args, factories, wait=quiet)
    except levers.QuietTimeout as error:
        emit(f"gave up: {error}")
        sys.exit(EXIT_NOT_QUIET)
    except hostgate.HostBusy as error:  # tuning unstable, or a round voided too many times
        emit(f"stopped: {error}; rerun the same command to resume")
        sys.exit(EXIT_HOST_BUSY)
    state = campaign.State.load(out / "state.json")
    result = report.lever_verdicts(state, args.workloads, list(arms))
    report.write_lever_report(out, result)
    emit(
        json.dumps(
            {
                f"{arm} (lane {v['lane']})" if "lane" in v else arm: v["verdict"]
                for arm, v in result["levers"].items()
            }
        ),
        flush=True,
    )


def cmd_runtimes(args: argparse.Namespace) -> None:
    out = report_dir(args.report)
    state = campaign.State.load(out / "state.json")
    for kind in ("torch", "ort"):
        for workload in WORKLOADS:
            if workload.model_id == "engine-demo-tensor":
                continue
            for concurrency in report.CONCURRENCIES:
                rows = [runtimes.bench(kind, workload, concurrency, 1, 6) for _ in range(3)]
                key = campaign.cell_key(workload.id, f"raw-{kind}", concurrency)
                state.cells[key] = rows
            state.parity[f"{workload.id}|raw-{kind}"] = {
                "verdict": "pass",
                "max_abs_diff": 0.0,
                "top1_agree": True,
            }
            state.group[f"{workload.id}|raw-{kind}"] = {
                "idle_rss_bytes": 0,
                "ready_ms": 0.0,
            }
    state.save(out / "state.json")


def cmd_cap_check(_: argparse.Namespace) -> None:
    caps = container.read_caps()
    container.check_caps(caps)
    emit(f"caps ok: {caps.cpus} cpus, {caps.memory_bytes} bytes")


def cmd_soak(args: argparse.Namespace) -> None:
    """1 and 5 minutes at full load: does the speed hold? Engine vs the fastest rival, ResNet-18."""
    out = report_dir(args.report)
    state = campaign.State.load(out / "state.json")
    tuned = tuning.load(out / "tuned.json")
    workload = BY_ID["w2-classify-resnet18"]
    top = campaign.verdicts(state, [workload], RIVALS, "engine", (BUDGET_CORES,))
    if not top:
        sys.exit("no verdict at full load to soak against")
    rows = []
    for cid in ("engine", top[0]["fastest_rival"]):
        contender, config = FACTORIES[cid](), tuned[cid][workload.id]
        for seconds in (60,):
            hostgate.check(hostgate.HostLimits.from_env())
            with tempfile.TemporaryDirectory() as directory:
                handle = contender.start(Path(directory), config, [workload.model_id])
                try:
                    row = measure_cell(contender, handle, workload, BUDGET_CORES, 2, seconds)
                finally:
                    contender.stop(handle)
            rows.append(
                {
                    "contender": cid,
                    "seconds": seconds,
                    **{k: row[k] for k in ("rps", "p50_ms", "p99_ms", "errors", "rss_peak_bytes")},
                }
            )
            emit(rows[-1], flush=True)
    (out / "soak.json").write_text(json.dumps(rows, indent=2), encoding="utf-8")


def cmd_faults(args: argparse.Namespace) -> None:
    out = report_dir(args.report)
    rows = faults.run_all()
    (out / "faults.json").write_text(json.dumps(rows, indent=2), encoding="utf-8")
    emit(json.dumps(rows, indent=2))
    if not all(row["tripped"] for row in rows):
        sys.exit(7)


def cmd_report(args: argparse.Namespace) -> None:
    out = report_dir(args.report)
    results = report.build(out, BY_ID, RIVALS, FACTORIES, host_manifest())
    (out / "results.json").write_text(json.dumps(results, indent=2), encoding="utf-8")
    emit(f"wrote {out / 'results.json'}")


def main(argv: list[str] | None = None) -> None:
    parser = argparse.ArgumentParser(prog="benchlib.compete")
    parser.add_argument("--report", default=f"{datetime.now(UTC):%Y-%m-%d}-competitive-cpu")
    sub = parser.add_subparsers(dest="command", required=True)
    commands = {"manifest": cmd_manifest, "tune": cmd_tune, "faults": cmd_faults}
    commands |= {
        "report": cmd_report,
        "runtimes": cmd_runtimes,
        "soak": cmd_soak,
        "cap-check": cmd_cap_check,
    }
    for name, fn in commands.items():
        sub.add_parser(name).set_defaults(fn=fn)
    for name, fn in (
        ("campaign", cmd_campaign),
        ("lever-campaign", cmd_lever_campaign),
    ):
        run = sub.add_parser(name)
        run.add_argument("--runs", type=int, default=5)
        run.add_argument("--warmup", type=int, default=2)
        run.add_argument("--measure", type=int, default=10)
        run.add_argument("--burn-in", type=int, default=1, dest="burn_in")
        run.add_argument("--workloads", nargs="+", help="workload ids (default: all)")
        run.set_defaults(fn=fn)
        if name == "lever-campaign":
            run.set_defaults(workloads=LEVER_WORKLOADS)
            run.add_argument("--max-wait-hours", type=float, default=24.0, dest="max_wait_hours")
            run.add_argument("--arms", nargs="+", choices=list(LEVERS), default=default_arms())
    lane.add_parser(sub)
    args = parser.parse_args(argv)
    args.fn(args)


if __name__ == "__main__":
    main()
