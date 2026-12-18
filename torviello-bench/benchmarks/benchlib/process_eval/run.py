# Copyright (c) 2026 Torviello.
"""Drive every externally reachable engine process and record its time, memory and CPU.

Usage (from torviello-bench/benchmarks):
  PYTHONPATH=.:contenders/_shared uv run --project contenders/_shared --with psutil \
      --with websockets --with openpyxl python -m benchlib.process_eval.run \
      --binary <torviello-engine release binary> --out <report dir>

Phase A runs at log level info and produces the Evaluation rows. Phase B restarts the
engine with the engine crate at debug and parses its `inference_timing` and
`prepare_done` events, which split an inference request into decode, permit wait and
forward time (the Stages sheet). Debug logging is never on during phase A.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import shutil
import subprocess
import tempfile
import time
from pathlib import Path
from typing import Any

import psutil

from benchlib import hostgate
from benchlib.contenders.base import descendants, terminate
from benchlib.paths import REPO_ROOT
from benchlib.process_eval.cases import Case, cases, parse_events, run_case, run_case_once
from benchlib.process_eval.console import emit
from benchlib.process_eval.engine_proc import (
    ALL_MODELS,
    CORS_ORIGIN,
    DEMO_AFFINE,
    DEMO_CLS,
    DEMO_DET,
    DEMO_STT,
    DEMO_TENSOR,
    DEMO_TTS,
    RESNET,
    SECRET,
    Engine,
    Http,
    op,
    start_engine,
)
from benchlib.process_eval.rows import (
    STAGE_CASES,
    batching_row,
    download_row,
    lifecycle,
    model_rows,
    rate_limit_row,
    stage_rows,
    ws_rows,
)
from benchlib.process_eval.sampler import (
    MIB,
    ProcessResult,
    cpu_seconds,
)

__all__ = [
    "cpu_seconds",
    "ALL_MODELS",
    "CORS_ORIGIN",
    "Case",
    "DEMO_AFFINE",
    "DEMO_CLS",
    "DEMO_DET",
    "DEMO_STT",
    "DEMO_TENSOR",
    "DEMO_TTS",
    "Engine",
    "Http",
    "RESNET",
    "SECRET",
    "STAGE_CASES",
    "batching_row",
    "cases",
    "download_row",
    "lifecycle",
    "model_rows",
    "op",
    "parse_events",
    "rate_limit_row",
    "run_case",
    "run_case_once",
    "stage_rows",
    "start_engine",
    "ws_rows",
]


# ---------------------------------------------------------------- main


def host_meta(binary: Path, libtorch: str) -> dict[str, Any]:
    def sh(*command: str) -> str:
        return subprocess.run(command, check=False, capture_output=True, text=True).stdout.strip()  # noqa: S603

    return {
        "date": time.strftime("%Y-%m-%d"),
        "chip": sh("/usr/sbin/sysctl", "-n", "machdep.cpu.brand_string"),
        "logical_cpus": os.cpu_count(),
        "ram_gib": round(psutil.virtual_memory().total / 2**30, 1),
        "os": f"macOS {platform.mac_ver()[0]}",
        "git_commit": sh("git", "-C", str(REPO_ROOT), "rev-parse", "HEAD"),
        "binary": str(binary),
        "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
        "libtorch_lib": libtorch,
        "load_avg_at_start": os.getloadavg(),
    }


# The repository CPU rule: stop above 2 x logical CPUs. This evaluation measures the engine alone, so the
# competitive benchmark's stricter HostLimits default (5) does not apply.
MAX_LOAD = 20.0
MAX_CPU_BUSY = 60.0


def add_gate_args(parser: argparse.ArgumentParser) -> None:
    parser.add_argument(
        "--max-load", type=float, default=MAX_LOAD, help="refuse to start above this 1-minute load"
    )
    parser.add_argument(
        "--max-cpu-busy", type=float, default=MAX_CPU_BUSY, help="refuse above this CPU busy %%"
    )


def gate(args: argparse.Namespace) -> dict[str, Any] | None:
    """The host record, or None after printing why the host is refused (the caller exits 3)."""
    try:
        return hostgate.check(
            hostgate.HostLimits(max_load1=args.max_load, max_cpu_busy_pct=args.max_cpu_busy)
        )
    except hostgate.HostBusy as busy:
        emit(f"host_gate refused: {busy}", flush=True)
        return None


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument(
        "--libtorch-lib",
        default=os.environ.get(
            "BENCH_LIBTORCH_LIB", str(Path.home() / ".cache/torviello/libtorch/torch/lib")
        ),
    )
    parser.add_argument("-n", type=int, default=100, help="base iterations per request row")
    parser.add_argument("--warmup", type=int, default=10)
    parser.add_argument("--restarts", type=int, default=5)
    parser.add_argument("--load-cycles", type=int, default=5)
    parser.add_argument("--build", default="", help="the cargo command that produced --binary")
    add_gate_args(parser)
    args = parser.parse_args(argv)
    host = gate(args)
    if host is None:
        return 3
    args.binary = args.binary.resolve()
    args.out.mkdir(parents=True, exist_ok=True)
    meta = host_meta(args.binary, args.libtorch_lib)
    meta["build"] = args.build
    meta["host_gate"] = host | {"max_load": args.max_load, "max_cpu_busy": args.max_cpu_busy}
    root = Path(tempfile.mkdtemp(prefix="process-eval-"))
    results: list[ProcessResult] = []
    try:
        emit("phase A: lifecycle", flush=True)
        results += lifecycle(args.binary, root, args.libtorch_lib, args.restarts)
        engine = start_engine(args.binary, root / "main", args.libtorch_lib, {})
        try:
            client = Http(engine.port)
            emit("phase A: model load/unload", flush=True)
            results += model_rows(engine, client, args.load_cycles)
            for model in ALL_MODELS:
                client.call("POST", f"/models/{model}/load", headers=engine.headers)
            for case in cases(args.n):
                emit(f"phase A: {case.pid} {case.name}", flush=True)
                results.append(run_case(engine, case, args.warmup))
            emit("phase A: websocket", flush=True)
            results += ws_rows(engine, args.n)
            meta["rss_all_models_loaded_mib"] = engine.ps.memory_info().rss / MIB
            meta["threads_all_models_loaded"] = engine.ps.num_threads()
            meta["descendant_pids"] = len(descendants(engine.process.pid))
        finally:
            terminate(engine.process)
            shutil.copyfile(root / "main" / "engine.log", args.out / "engine-phase-a.log")
        emit("phase A: rate limit", flush=True)
        results.append(rate_limit_row(args.binary, root, args.libtorch_lib, args.n))
        emit("phase A: download (local source)", flush=True)
        results.append(download_row(args.binary, root, args.libtorch_lib, args.restarts))
        emit("phase A: dynamic batching", flush=True)
        results.append(batching_row(args.binary, root, args.libtorch_lib, args.n, args.warmup))
        emit("phase B: stage breakdown (debug logs)", flush=True)
        stages = stage_rows(args.binary, root, args.libtorch_lib, max(20, args.n // 2), args.warmup)
    finally:
        meta["load_avg_at_end"] = os.getloadavg()
    results.sort(key=lambda r: r.process_id)
    (args.out / "results.json").write_text(
        json.dumps(
            {"meta": meta, "processes": [r.row() for r in results], "stages": stages}, indent=2
        )
    )
    shutil.rmtree(root, ignore_errors=True)
    emit(f"wrote {args.out / 'results.json'}", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
