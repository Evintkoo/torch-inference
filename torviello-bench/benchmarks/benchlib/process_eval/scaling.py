# Copyright (c) 2026 Torviello.
"""Scaling of each engine process: with concurrent clients, and with input size.

  PYTHONPATH=.:contenders/_shared uv run --project contenders/_shared --with psutil \
      --with websockets --with openpyxl python -m benchlib.process_eval.scaling \
      --binary <release binary> --out <report dir>

Concurrency: `oha` (the bench's load generator) drives one route at C closed-loop clients
for a warmup then a measured window, while the engine's CPU time and RSS are sampled. The
engine queues instead of shedding (TORCH_INFERENCE_QUEUE_WAIT_MS=2000, as in the
competitive bench), so throughput is not inflated by fast 429s; any non-2xx is counted.

Input size: one route at one client, the input grown step by step, measured with
`sampler.measure` exactly like the Evaluation sheet.
"""

from __future__ import annotations

import argparse
import json
import os
import resource
import subprocess
import tempfile
import time
from dataclasses import KW_ONLY, asdict, dataclass, field
from pathlib import Path
from typing import Any

import psutil

from benchlib.loadgen import OHA, generator_threads_for, parse_oha
from benchlib.process_eval import inputs
from benchlib.process_eval.console import emit
from benchlib.process_eval.run import (
    ALL_MODELS,
    DEMO_AFFINE,
    DEMO_CLS,
    DEMO_DET,
    DEMO_STT,
    DEMO_TTS,
    RESNET,
    Http,
    add_gate_args,
    gate,
    host_meta,
    start_engine,
    terminate,
)  # fmt: skip
from benchlib.process_eval.sampler import MIB, RssSampler, cpu_seconds, measure

LEVELS = (1, 2, 4, 8, 16, 32, 64)
QUEUE_ENV = {"TORCH_INFERENCE_QUEUE_WAIT_MS": "2000", "INFERENCE_MAX_QUEUE_DEPTH": "100000"}
GENERATOR_BUSY_LIMIT = 0.85
# Cores other processes may use during a measured window before the level is invalid.
MAX_FOREIGN_CORES = 2.0


@dataclass(frozen=True)
class Route:
    eval_id: str
    name: str
    method: str
    path: str
    body: tuple[bytes, str] | None = None
    auth: bool = True


def routes() -> list[Route]:
    return [
        Route("E30", "GET /health/live", "GET", "/health/live", auth=False),
        Route("E33", "GET /models (auth + catalog)", "GET", "/models"),
        Route("E50", "POST /classify demo 32x32", "POST", "/classify", inputs.classify(DEMO_CLS, [inputs.image(32, 32)])),
        Route("E52", "POST /classify ResNet-18 224x224", "POST", "/classify", inputs.classify(RESNET, [inputs.image(224, 224, "JPEG")])),
        Route("E57", "POST /detect demo 64x64", "POST", "/detect", inputs.detect(DEMO_DET, inputs.image(64, 64))),
        Route("E58", "POST /infer [1,1024]", "POST", "/infer", inputs.tensor(DEMO_AFFINE, [1, 1024])),
        Route("E60", "POST /stt demo 1 s", "POST", "/stt", inputs.stt(DEMO_STT, inputs.wav(1.0))),
        Route("E63", "POST /tts demo", "POST", "/tts", inputs.tts(DEMO_TTS, "hello world")),
    ]  # fmt: skip


@dataclass
class ConcurrencyRow:
    eval_id: str
    name: str
    clients: int
    rps: float
    p50_ms: float
    p95_ms: float
    p99_ms: float
    ok: int
    errors: int
    engine_cores: float
    cpu_ms_per_request: float
    rss_peak_mib: float
    rss_delta_mib: float
    generator_busy: float
    load_avg_1m: float
    notes: str = ""
    _: KW_ONLY  # the level verdict is passed by name (T-GATE-04)
    foreign_cores: float = 0.0
    statuses: dict[str, int] = field(default_factory=dict)
    valid: bool = True


@dataclass(frozen=True)
class LevelVerdict:
    valid: bool
    note: str


def statuses_of(report: dict[str, Any]) -> dict[str, int]:
    """Every HTTP status oha saw in one level, 2xx and not (the shared LoadResult keeps only totals)."""
    return {
        str(code): int(count) for code, count in report.get("statusCodeDistribution", {}).items()
    }


def system_busy_seconds() -> float:
    """CPU seconds this host has spent not idle since boot, all cores summed."""
    times = psutil.cpu_times()
    return sum(times) - times.idle - getattr(times, "iowait", 0.0)


def foreign_cores(busy_s: float, engine_s: float, generator_s: float, window_s: float) -> float:
    """Cores used during a window by processes other than the engine and the load generator."""
    if window_s <= 0:
        return 0.0
    return max(0.0, (busy_s - engine_s - generator_s) / window_s)


def classify_level(foreign: float, limit: float) -> LevelVerdict:
    """A level is kept either way; one where other processes used more than `limit` cores is invalid."""
    if foreign > limit:
        return LevelVerdict(
            False, f"invalid: other processes used {foreign:.1f} cores > {limit:.1f}"
        )
    return LevelVerdict(True, "")


def _oha(url: str, route: Route, clients: int, seconds: float, headers: dict[str, str],
         body_path: Path | None) -> tuple[dict[str, Any], float]:  # fmt: skip
    threads = generator_threads_for(clients)
    command = [OHA, "--no-tui", "--output-format", "json", "-z", f"{seconds}s", "-c", str(clients),
               "--worker-threads", str(threads), "-m", route.method]  # fmt: skip
    if route.body and body_path:
        command += ["-T", route.body[1], "-D", str(body_path)]
    for name, value in headers.items():
        command += ["-H", f"{name}: {value}"]
    command.append(url)
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    started = time.monotonic()
    done = subprocess.run(command, check=False, capture_output=True, text=True)  # noqa: S603
    wall = time.monotonic() - started
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    if done.returncode != 0:
        raise RuntimeError(f"oha failed ({done.returncode}): {done.stderr[-300:]}")
    busy = ((after.ru_utime - before.ru_utime) + (after.ru_stime - before.ru_stime)) / (
        wall * threads
    )
    return json.loads(done.stdout), busy


def concurrency(
    engine: Any,
    warmup_s: float,
    measure_s: float,
    levels: tuple[int, ...],
    max_foreign: float = MAX_FOREIGN_CORES,
) -> list[ConcurrencyRow]:
    rows = []
    with tempfile.TemporaryDirectory() as scratch:
        for route in routes():
            body_path = None
            if route.body:
                body_path = Path(scratch) / f"{route.eval_id}.bin"
                body_path.write_bytes(route.body[0])
            url = f"http://127.0.0.1:{engine.port}{route.path}"
            headers = engine.headers if route.auth else {}
            for clients in levels:
                emit(f"scaling: {route.eval_id} c={clients}", flush=True)
                _oha(url, route, clients, warmup_s, headers, body_path)
                rss0, cpu0 = engine.ps.memory_info().rss, cpu_seconds(engine.ps)
                system0 = system_busy_seconds()
                children0, self0 = (
                    resource.getrusage(resource.RUSAGE_CHILDREN),
                    resource.getrusage(resource.RUSAGE_SELF),
                )
                with RssSampler(engine.ps) as sampler:
                    started = time.perf_counter()
                    report, busy = _oha(url, route, clients, measure_s, headers, body_path)
                    window = time.perf_counter() - started
                cpu = cpu_seconds(engine.ps) - cpu0
                # oha (a child) and this harness (its RSS sampler thread) are the sweep's own load too.
                children, self1 = (
                    resource.getrusage(resource.RUSAGE_CHILDREN),
                    resource.getrusage(resource.RUSAGE_SELF),
                )
                generator = sum(getattr(after, f) - getattr(before, f) for after, before in
                                ((children, children0), (self1, self0)) for f in ("ru_utime", "ru_stime"))  # fmt: skip
                foreign = foreign_cores(system_busy_seconds() - system0, cpu, generator, window)
                # A closed-loop window ends with up to C requests in flight; oha reports those as
                # "aborted due to deadline". They are not engine failures, so they are not counted.
                aborted = int(report.get("errorDistribution", {}).pop("aborted due to deadline", 0))
                statuses = statuses_of(report)
                load = parse_oha(report)
                total = load.ok + load.errors
                load_end = os.getloadavg()[0]
                verdict = classify_level(foreign, max_foreign)
                notes = [verdict.note] if verdict.note else []
                if busy > GENERATOR_BUSY_LIMIT:
                    notes.append(f"generator {busy:.0%} busy: throughput may be generator-bound")
                if load.errors:
                    notes.append(f"{load.errors} non-2xx/errored of {total}")
                rows.append(ConcurrencyRow(
                    route.eval_id, route.name, clients, load.rps, load.p50_ms, load.p95_ms, load.p99_ms,
                    load.ok, load.errors, cpu / window, cpu * 1000 / (total + aborted) if total + aborted else 0.0,
                    sampler.peak / MIB, (sampler.peak - rss0) / MIB, round(busy, 3),
                    load_end, "; ".join(notes),
                    statuses=statuses, valid=verdict.valid, foreign_cores=round(foreign, 2),
                ))  # fmt: skip
    return rows


@dataclass(frozen=True)
class SizeStep:
    sweep: str
    label: str
    size: float
    unit: str
    method: str
    path: str
    body: tuple[bytes, str]


def size_steps() -> list[SizeStep]:
    steps = []
    for count in (1, 2, 4, 8):
        images = [inputs.image(224, 224, "JPEG", seed=s) for s in range(count)]
        steps.append(SizeStep("Images per /classify request (ResNet-18, 224x224 JPEG)", f"{count} image{'s' if count > 1 else ''}", count,
                              "images", "POST", "/classify", inputs.classify(RESNET, images)))  # fmt: skip
    for side in (64, 128, 224, 512, 1024):
        steps.append(SizeStep("Image resolution on /classify (ResNet-18, 1 JPEG)", f"{side}x{side}", side * side / 1e6,
                              "megapixels", "POST", "/classify", inputs.classify(RESNET, [inputs.image(side, side, "JPEG")])))  # fmt: skip
    for seconds in (1, 5, 10, 30, 60):
        steps.append(SizeStep("Audio length on /stt (demo CTC, 16 kHz WAV)", f"{seconds} s", seconds, "seconds",
                              "POST", "/stt", inputs.stt(DEMO_STT, inputs.wav(float(seconds)))))  # fmt: skip
    # 81,920 values is about 1.7 MB of JSON, kept under 2 MiB so the old binary (extractor default 2 MiB, fixed in 21983166) can run the same sweep.
    for elements in (1024, 16384, 65536, 81920):
        steps.append(SizeStep("Tensor size on /infer (affine, JSON float32)", f"{elements:,} values", elements,
                              "values", "POST", "/infer", inputs.tensor(DEMO_AFFINE, [1, elements])))  # fmt: skip
    for repeat in (1, 4, 16):
        text = " ".join(["hello world"] * repeat)
        steps.append(SizeStep("Text length on /tts (demo)", f"{len(text)} chars", len(text), "characters",
                              "POST", "/tts", inputs.tts(DEMO_TTS, text)))  # fmt: skip
    return steps


def input_size(engine: Any, n: int, warmup: int) -> list[dict[str, Any]]:
    rows = []
    for index, step in enumerate(size_steps(), start=1):
        emit(f"scaling: input {step.sweep} {step.label}", flush=True)
        client = Http(engine.port)
        body, ctype = step.body

        def operation(c: Http = client, s: SizeStep = step, b: bytes = body, t: str = ctype) -> str:
            return str(c.call(s.method, s.path, b, t, engine.headers)[0])

        heavy = (
            step.size >= 4
            and step.unit == "images"
            or step.size >= 0.25
            and step.unit == "megapixels"
        )
        result = measure(engine.ps, f"S{index:02d}", step.label, step.sweep, operation,
                         max(10, n // 4) if heavy else n, warmup)  # fmt: skip
        row = result.row()
        row |= {"sweep": step.sweep, "size": step.size, "unit": step.unit, "body_bytes": len(body)}
        rows.append(row)
    return rows


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--libtorch-lib", default=os.environ.get(
        "BENCH_LIBTORCH_LIB", str(Path.home() / ".cache/torviello/libtorch/torch/lib")))  # fmt: skip
    parser.add_argument("--warmup-s", type=float, default=1.0)
    parser.add_argument("--measure-s", type=float, default=4.0)
    parser.add_argument("--levels", default=",".join(map(str, LEVELS)))
    parser.add_argument("-n", type=int, default=60)
    parser.add_argument("--warmup", type=int, default=5)
    add_gate_args(parser)
    parser.add_argument(
        "--max-foreign-cores",
        type=float,
        default=MAX_FOREIGN_CORES,
        help="a level is invalid if other processes used more cores than this",
    )
    args = parser.parse_args(argv)
    host = gate(args)
    if host is None:
        return 3
    args.binary = args.binary.resolve()
    levels = tuple(int(level) for level in args.levels.split(","))
    meta = host_meta(args.binary, args.libtorch_lib) | {
        "levels": levels, "warmup_s": args.warmup_s, "measure_s": args.measure_s, "engine_env": QUEUE_ENV,
        "host_gate": host | {"max_load": args.max_load, "max_cpu_busy": args.max_cpu_busy},
    }  # fmt: skip
    root = Path(tempfile.mkdtemp(prefix="process-scaling-"))
    engine = start_engine(args.binary, root / "scaling", args.libtorch_lib, QUEUE_ENV)
    try:
        client = Http(engine.port)
        for model in ALL_MODELS:
            client.call("POST", f"/models/{model}/load", headers=engine.headers)
        size_rows = input_size(engine, args.n, args.warmup)
        concurrency_rows = concurrency(
            engine, args.warmup_s, args.measure_s, levels, args.max_foreign_cores
        )
    finally:
        terminate(engine.process)
        meta["load_avg_at_end"] = os.getloadavg()
    args.out.mkdir(parents=True, exist_ok=True)
    (args.out / "scaling.json").write_text(json.dumps({
        "meta": meta,
        "concurrency": [asdict(row) for row in concurrency_rows],
        "input_size": size_rows,
    }, indent=2))  # fmt: skip
    emit(f"wrote {args.out / 'scaling.json'}", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
