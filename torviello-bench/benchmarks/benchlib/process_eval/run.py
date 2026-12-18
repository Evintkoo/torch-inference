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
import base64
import hashlib
import http.client
import json
import os
import platform
import shutil
import signal
import statistics
import subprocess
import tempfile
import time
from collections.abc import Callable
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

import psutil
from websockets.sync.client import connect as ws_connect

from benchlib import engine_assets, hostgate
from benchlib.contenders.base import descendants, free_port, spawn, terminate, wait_live
from benchlib.paths import DEFAULT_CONFIG, REPO_ROOT
from benchlib.process_eval import inputs
from benchlib.process_eval.sampler import (
    MIB,
    ProcessResult,
    cpu_seconds,
    measure,
    percentile,
)
from benchlib.protocol import make_jwt

SECRET = "bench-secret-0123456789-abcdefghijklmnop"  # noqa: S105 (loopback benchmark only)
DEMO_CLS, RESNET = "engine-demo-torchscript", "bench-resnet18"
DEMO_DET, DEMO_STT, DEMO_TTS = "engine-demo-detector", "engine-demo-stt", "engine-demo-tts"
DEMO_AFFINE, DEMO_TENSOR = "engine-demo-affine", "engine-demo-tensor"
CORS_ORIGIN = "https://console.torviello.local"  # default.toml cors_allowed_origin
ALL_MODELS = [DEMO_CLS, DEMO_AFFINE, DEMO_DET, DEMO_STT, DEMO_TTS, DEMO_TENSOR, RESNET]


@dataclass
class Engine:
    process: subprocess.Popen[bytes]
    port: int
    log: Path
    ps: psutil.Process
    token: str
    started_ms: float
    headers: dict[str, str] = field(default_factory=dict)


def start_engine(binary: Path, work: Path, libtorch: str, env_extra: dict[str, str],
                 reuse_assets: bool = False) -> Engine:  # fmt: skip
    """`reuse_assets` keeps the model root already under `work` instead of copying it again."""
    work.mkdir(parents=True, exist_ok=True)
    if reuse_assets:
        model_root, registry = work / "models", work / "model-registry.toml"
    else:
        model_root, registry = engine_assets.build(work)
    port = free_port()
    env = {
        "TORCH_CONFIG": str(REPO_ROOT / DEFAULT_CONFIG),
        "TORCH_PORT": str(port),
        "TORCH_MODEL_ROOT": str(model_root),
        "TORCH_MODEL_REGISTRY": str(registry),
        "TORCH_MAX_LOADED_MODELS": "0",
        "TORCH_RATE_LIMIT_PER_MINUTE": "1000000000",
        "INFERENCE_MAX_QUEUE_DEPTH": "100000",
        "INFERENCE_MAX_BODY_BYTES": str(16 * 1024 * 1024),
        "TORCH_DATABASE_URL": f"sqlite://{work}/engine.db",
        "TORCH_AUTH_JWT_SECRET": SECRET,
        "DYLD_LIBRARY_PATH": libtorch,
        "LD_LIBRARY_PATH": libtorch,
        "RUST_LOG": "info",
    } | env_extra
    log = work / "engine.log"
    started = time.perf_counter()
    process = spawn([str(binary)], env, log)
    wait_live(port, "/health/live", 60)
    started_ms = (time.perf_counter() - started) * 1000
    token = make_jwt(SECRET)
    return Engine(process, port, log, psutil.Process(process.pid), token, started_ms,
                  {"Authorization": f"Bearer {token}"})  # fmt: skip


class Http:
    """One keep-alive connection, so a row measures the route and not TCP setup."""

    def __init__(self, port: int) -> None:
        self.port = port
        self.connection = http.client.HTTPConnection("127.0.0.1", port, timeout=120)

    def call(self, method: str, path: str, body: bytes | None = None,
             content_type: str | None = None, headers: dict[str, str] | None = None) -> tuple[int, bytes]:  # fmt: skip
        sent = dict(headers or {})
        if content_type:
            sent["Content-Type"] = content_type
        for attempt in range(2):
            try:
                try:
                    self.connection.request(method, path, body=body, headers=sent)
                except (BrokenPipeError, ConnectionResetError):
                    # An early answer (413 before the body is read) closes the socket while
                    # the client is still sending; the answer is usually already buffered.
                    pass
                response = self.connection.getresponse()
                return response.status, response.read()
            except (http.client.HTTPException, OSError):
                self.connection.close()
                self.connection = http.client.HTTPConnection("127.0.0.1", self.port, timeout=120)
                if attempt:
                    return 0, b"connection reset before a response"
        raise AssertionError("unreachable")


def op(client: Http, method: str, path: str, body: bytes | None = None,
       content_type: str | None = None, auth: dict[str, str] | None = None) -> Callable[[], str]:  # fmt: skip
    def run() -> str:
        return str(client.call(method, path, body, content_type, auth)[0])

    return run


# ---------------------------------------------------------------- lifecycle rows


def lifecycle(binary: Path, root: Path, libtorch: str, restarts: int) -> list[ProcessResult]:
    """Startup, idle and shutdown, measured over `restarts` fresh processes."""
    start_ms, start_cpu, start_rss, stop_ms, stop_cpu = [], [], [], [], []
    idle_cpu_pct, idle_rss = [], []
    for index in range(restarts):
        engine = start_engine(binary, root / f"life{index}", libtorch, {})
        start_ms.append(engine.started_ms)
        start_cpu.append(cpu_seconds(engine.ps) * 1000)
        start_rss.append(engine.ps.memory_info().rss / MIB)
        before = cpu_seconds(engine.ps)
        time.sleep(3)
        idle_cpu_pct.append(100 * (cpu_seconds(engine.ps) - before) / 3)
        idle_rss.append(engine.ps.memory_info().rss / MIB)
        cpu_at_stop = cpu_seconds(engine.ps)
        started = time.perf_counter()
        engine.process.send_signal(signal.SIGTERM)
        # psutil keeps cpu_times readable until the zombie is reaped by wait()
        final_cpu = cpu_at_stop
        while engine.process.poll() is None:
            try:
                final_cpu = cpu_seconds(engine.ps)
            except psutil.Error:
                break
            time.sleep(0.001)
        engine.process.wait(30)
        stop_ms.append((time.perf_counter() - started) * 1000)
        stop_cpu.append((final_cpu - cpu_at_stop) * 1000)
    load = os.getloadavg()[0]

    def row(pid: str, name: str, walls: list[float], cpu: list[float], rss: list[float],
            util: float, notes: str) -> ProcessResult:  # fmt: skip
        return ProcessResult(
            pid, name, "Lifecycle", len(walls), statistics.fmean(walls), percentile(walls, 0.5),
            percentile(walls, 0.95), percentile(walls, 0.99), min(walls), max(walls),
            statistics.fmean(cpu), util, 0.0, max(rss), statistics.fmean(rss), max(rss),
            {"ok": len(walls)}, load, notes,
        )  # fmt: skip

    start_util = 100 * sum(start_cpu) / sum(start_ms)
    stop_util = 100 * sum(stop_cpu) / sum(stop_ms) if sum(stop_ms) else 0.0
    return [
        row("E01", "Process start: spawn to /health/live 200", start_ms, start_cpu, start_rss,
            start_util, "Config load + schema validation, registry/catalog, accelerator plan, pool, "
            "persistence open+migrate, bind. CPU = engine CPU consumed by the moment it is live; "
            "wall includes the 2 ms-granularity readiness poll."),
        row("E02", "Idle (no requests, 3 s window, no models loaded)", [3000.0] * restarts,
            [3 * p * 10 for p in idle_cpu_pct], idle_rss, statistics.fmean(idle_cpu_pct),
            "Background cost of an idle engine: timers, retention, pool. CPU per op = CPU over the 3 s window."),
        row("E03", "Graceful shutdown: SIGTERM to process exit", stop_ms, stop_cpu, start_rss,
            stop_util, "Drain + close store. RSS columns repeat the start RSS."),
    ]  # fmt: skip


# ---------------------------------------------------------------- model lifecycle rows


def model_rows(engine: Engine, client: Http, cycles: int) -> list[ProcessResult]:
    rows: list[ProcessResult] = []
    for index, model in enumerate(ALL_MODELS):
        load_ms, unload_ms, load_cpu, unload_cpu, peaks, deltas, kept = [], [], [], [], [], [], []
        statuses: dict[str, int] = {}
        for _ in range(cycles):
            from benchlib.process_eval.sampler import RssSampler

            rss0, cpu0 = engine.ps.memory_info().rss, cpu_seconds(engine.ps)
            with RssSampler(engine.ps) as sampler:
                started = time.perf_counter()
                status, _ = client.call("POST", f"/models/{model}/load", headers=engine.headers)
                load_ms.append((time.perf_counter() - started) * 1000)
            load_cpu.append((cpu_seconds(engine.ps) - cpu0) * 1000)
            peaks.append(sampler.peak / MIB)
            deltas.append((sampler.peak - rss0) / MIB)
            kept.append((engine.ps.memory_info().rss - rss0) / MIB)
            statuses[f"load {status}"] = statuses.get(f"load {status}", 0) + 1
            cpu1 = cpu_seconds(engine.ps)
            started = time.perf_counter()
            status, _ = client.call("POST", f"/models/{model}/unload", headers=engine.headers)
            unload_ms.append((time.perf_counter() - started) * 1000)
            unload_cpu.append((cpu_seconds(engine.ps) - cpu1) * 1000)
            statuses[f"unload {status}"] = statuses.get(f"unload {status}", 0) + 1
        load = os.getloadavg()[0]
        for kind, pid, walls, cpu, extra in (
            ("load", f"E1{index}", load_ms, load_cpu,
             f"Resident memory kept after load (mean): {statistics.fmean(kept):.1f} MiB. "
             "Read asset, verify SHA-256 against the manifest, TorchScript deserialize, "
             "warm-up/probe; synchronous (returns 202 with state ready)."),
            ("unload", f"E2{index}", unload_ms, unload_cpu,
             "Reference-aware unload: drain in-flight users, drop the module."),
        ):  # fmt: skip
            rows.append(
                ProcessResult(
                    pid,
                    f"Model {kind}: {model}",
                    "Model lifecycle",
                    len(walls),
                    statistics.fmean(walls),
                    percentile(walls, 0.5),
                    percentile(walls, 0.95),
                    percentile(walls, 0.99),
                    min(walls),
                    max(walls),
                    statistics.fmean(cpu),
                    100 * sum(cpu) / sum(walls),
                    0.0,
                    max(peaks),
                    0.0,
                    max(deltas) if kind == "load" else 0.0,
                    {k: v for k, v in statuses.items() if k.startswith(kind)},
                    load,
                    extra,
                )  # fmt: skip
            )
    return rows


# ---------------------------------------------------------------- request rows


@dataclass(frozen=True)
class Case:
    pid: str
    name: str
    area: str
    method: str
    path: str
    body: tuple[bytes, str] | None = None
    auth: str = "valid"  # valid | none | bad
    n: int = 200
    notes: str = ""
    concurrency: int = 1


def cases(n: int) -> list[Case]:
    png32 = inputs.image(32, 32)
    jpg224 = inputs.image(224, 224, "JPEG")
    png64 = inputs.image(64, 64)
    big = inputs.image(1024, 1024, "JPEG")
    wav1, wav10 = inputs.wav(1.0), inputs.wav(10.0)
    heavy = max(20, n // 4)
    return [
        Case("E30", "GET /health/live (liveness)", "Health", "GET", "/health/live", auth="none", n=n * 5),
        Case("E31", "GET /health (status)", "Health", "GET", "/health", auth="none", n=n * 5),
        Case("E32", "GET /health/ready (readiness + accelerator)", "Health", "GET", "/health/ready", auth="none", n=n * 5),
        Case("E33", "GET /models (catalog list)", "Catalog", "GET", "/models", n=n * 5),
        Case("E34", "GET /models/{id} (catalog entry)", "Catalog", "GET", f"/models/{RESNET}", n=n * 5),
        Case("E35", "GET /models/{id}/status (acquisition status)", "Acquisition", "GET", f"/models/{RESNET}/status", n=n * 5),
        Case("E36", "GET /metrics (Prometheus render)", "Observability", "GET", "/metrics", auth="none", n=n * 5),
        Case("E37", "GET /system (system info)", "System", "GET", "/system", n=n * 5),
        Case("E38", "GET /openapi.yaml (contract)", "Docs", "GET", "/openapi.yaml", auth="none", n=n * 2),
        Case("E39", "GET /docs (Scalar page)", "Docs", "GET", "/docs", auth="none", n=n * 2),
        Case("E40", "GET /assets/scalar.js (static bundle)", "Docs", "GET", "/assets/scalar.js", auth="none", n=n),
        Case("E41", "Auth reject: no bearer token (401)", "Auth", "GET", "/models", auth="none", n=n * 5),
        Case("E42", "Auth reject: bad HS256 signature (401)", "Auth", "GET", "/models", auth="bad", n=n * 5),
        Case("E43", "Unknown route (404 after auth)", "Routing", "GET", "/no/such/route", n=n * 5),
        Case("E44", "Wrong method (405)", "Routing", "DELETE", "/health/live", auth="none", n=n * 5),
        Case("E45", "Not implemented route (501 /v1/chat/completions)", "Routing", "POST", "/v1/chat/completions", body=(b"{}", "application/json"), n=n * 5),
        Case("E46", "Body over limit (413)", "Transport limits", "POST", "/classify", body=inputs.classify(DEMO_CLS, [b"\0" * (17 * 1024 * 1024)]), n=max(10, n // 10),
             notes="17 MiB multipart vs 16 MiB INFERENCE_MAX_BODY_BYTES."),
        Case("E47", "Invalid image bytes (400 decode failure)", "Validation", "POST", "/classify", body=inputs.classify(DEMO_CLS, [b"not an image" * 10]), n=n * 2),
        Case("E48", "Task mismatch (409 detect on a classifier)", "Validation", "POST", "/detect", body=inputs.detect(DEMO_CLS, png64), n=n * 2),
        Case("E50", "POST /classify demo 32x32, 1 image", "Classify", "POST", "/classify", body=inputs.classify(DEMO_CLS, [png32]), n=n * 2),
        Case("E51", "POST /classify demo 32x32, 8 images", "Classify", "POST", "/classify", body=inputs.classify(DEMO_CLS, [inputs.image(32, 32, seed=s) for s in range(8)]), n=n),
        Case("E52", "POST /classify ResNet-18 224x224 JPEG, 1 image", "Classify", "POST", "/classify", body=inputs.classify(RESNET, [jpg224]), n=n),
        Case("E53", "POST /classify ResNet-18, 8 images in one request", "Classify", "POST", "/classify", body=inputs.classify(RESNET, [inputs.image(224, 224, "JPEG", seed=s) for s in range(8)]), n=heavy),
        Case("E54", "POST /classify ResNet-18, 1024x1024 JPEG (decode + resize heavy)", "Classify", "POST", "/classify", body=inputs.classify(RESNET, [big]), n=heavy,
             notes="Before 21983166 a 1024x1024 PNG (3.1 MB) was answered 400 invalid_input by the multipart extractor's 2 MiB default; since then the configured body limit applies to every extractor."),
        Case("E55", "POST /classify ResNet-18, 8 concurrent clients (one op = 8 requests)", "Classify", "POST", "/classify", body=inputs.classify(RESNET, [jpg224]), n=heavy, concurrency=8,
             notes="Wall per op = time for a wave of 8 parallel 1-image requests; CPU util shows cores used."),
        Case("E56", "POST /api/v1/classify alias (demo, 1 image)", "Classify", "POST", "/api/v1/classify", body=inputs.classify(DEMO_CLS, [png32]), n=n),
        Case("E57", "POST /detect demo 64x64 (forward + NMS)", "Detect", "POST", "/detect", body=inputs.detect(DEMO_DET, png64), n=n * 2),
        Case("E58", "POST /infer affine float32 [1,1024] JSON", "Tensor", "POST", "/infer", body=inputs.tensor(DEMO_AFFINE, [1, 1024]), n=n * 2),
        Case("E59", "POST /infer affine float32 [1,3,128,128] JSON (49k values, 1 MB)", "Tensor", "POST", "/infer", body=inputs.tensor(DEMO_AFFINE, [1, 3, 128, 128]), n=heavy,
             notes="Before 21983166 [1,3,224,224] (3.1 MB JSON) was refused 413 by the Bytes extractor's 2 MiB default even with INFERENCE_MAX_BODY_BYTES=16 MiB; since then the configured limit applies."),
        Case("E60", "POST /stt demo, 1 s 16 kHz WAV", "Speech-to-text", "POST", "/stt", body=inputs.stt(DEMO_STT, wav1), n=n),
        Case("E61", "POST /stt demo, 10 s 16 kHz WAV", "Speech-to-text", "POST", "/stt", body=inputs.stt(DEMO_STT, wav10), n=heavy),
        Case("E62", "POST /stt demo, 1 s 44.1 kHz WAV (resample path)", "Speech-to-text", "POST", "/stt", body=inputs.stt(DEMO_STT, inputs.wav(1.0, 44100)), n=n),
        Case("E63", "POST /tts demo, PCM (audio/L16)", "Text-to-speech", "POST", "/tts", body=inputs.tts(DEMO_TTS, "hello world"), n=n),
        Case("E64", "POST /tts demo, WAV container", "Text-to-speech", "POST", "/tts", body=inputs.tts(DEMO_TTS, "hello world", "wav"), n=n),
        Case("E65", "POST /tts/stream demo (chunked)", "Text-to-speech", "POST", "/tts/stream", body=inputs.tts(DEMO_TTS, "hello world"), n=n),
        Case("E66", "POST /classify demo, protobuf wire (1 image)", "Wire", "POST", "/classify", body=inputs.classify_protobuf(DEMO_CLS, [png32]), n=n * 2,
             notes="application/x-protobuf ClassifyRequest; compare with E50 (multipart) for the wire cost."),
        Case("E67", "POST /classify ResNet-18, protobuf wire (1 image)", "Wire", "POST", "/classify", body=inputs.classify_protobuf(RESNET, [jpg224]), n=n),
        Case("E75", "CORS preflight (OPTIONS /classify with Origin)", "Middleware", "OPTIONS", "/classify", auth="none", n=n * 5,
             notes="Origin = the configured cors_allowed_origin."),
    ]  # fmt: skip


def run_case(engine: Engine, case: Case, warmup: int) -> ProcessResult:
    headers = {
        "valid": engine.headers,
        "none": {},
        "bad": {"Authorization": f"Bearer {engine.token[:-4]}AAAA"},
    }[case.auth]
    if case.method == "OPTIONS":
        headers = {"Origin": CORS_ORIGIN, "Access-Control-Request-Method": "POST",
                   "Access-Control-Request-Headers": "authorization,content-type"}  # fmt: skip
    body, ctype = case.body if case.body else (None, None)
    if case.concurrency == 1:
        operation = op(Http(engine.port), case.method, case.path, body, ctype, headers)
    else:
        clients = [Http(engine.port) for _ in range(case.concurrency)]
        pool = ThreadPoolExecutor(case.concurrency)

        def operation() -> str:
            results = list(
                pool.map(lambda c: c.call(case.method, case.path, body, ctype, headers)[0], clients)
            )
            return "/".join(sorted({str(s) for s in results}))

    return measure(engine.ps, case.pid, case.name, case.area, operation, case.n, warmup, case.notes)


# ---------------------------------------------------------------- websocket rows


def ws_rows(engine: Engine, n: int) -> list[ProcessResult]:
    url = f"ws://127.0.0.1:{engine.port}"
    headers = engine.headers
    png32 = base64.b64encode(inputs.image(32, 32)).decode()
    png64 = base64.b64encode(inputs.image(64, 64)).decode()
    pcm = inputs.wav(0.5)
    audio = base64.b64encode(pcm).decode()

    def session(path: str, model: str) -> Any:
        socket = ws_connect(
            url + path, additional_headers=headers, subprotocols=["torviello.v1"], max_size=None
        )
        socket.send(json.dumps({"v": 1, "type": "config", "id": "c1", "model_id": model}))
        reply = json.loads(socket.recv(timeout=30))
        if reply.get("type") != "ready":
            raise RuntimeError(f"{path}: expected ready, got {reply}")
        return socket

    def setup() -> str:
        socket = session("/ws/classify", DEMO_CLS)
        socket.close()
        return "ready"

    def exchange(socket: Any, kind: str, data: str) -> Callable[[], str]:
        counter = iter(range(10**9))

        def run() -> str:
            socket.send(json.dumps({"v": 1, "type": kind, "id": f"m{next(counter)}", "data": data}))
            while True:
                reply = json.loads(socket.recv(timeout=60))
                if reply.get("type") not in {"ack", "progress"}:
                    return str(reply.get("type"))

        return run

    rows = [measure(engine.ps, "E70", "WS /ws/classify session: connect + config + ready + close", "WebSocket", setup, n, 3,
                    "Upgrade, bearer auth, torviello.v1 subprotocol, model bind.")]  # fmt: skip
    for pid, path, model, kind, data, name in (
        ("E71", "/ws/classify", DEMO_CLS, "image", png32, "WS /ws/classify: one 32x32 image message round trip"),
        ("E72", "/ws/detect", DEMO_DET, "image", png64, "WS /ws/detect: one 64x64 image message round trip"),
        ("E73", "/ws/audio", DEMO_STT, "audio", audio, "WS /ws/audio: one 0.5 s WAV message round trip"),
    ):  # fmt: skip
        socket = session(path, model)
        rows.append(measure(engine.ps, pid, name, "WebSocket", exchange(socket, kind, data), n * 2, 5,
                            "Base64 JSON frame in, typed result frame out."))  # fmt: skip
        socket.close()
    socket = session("/ws/classify", DEMO_CLS)
    rows.append(measure(engine.ps, "E74", "WS ping -> pong", "WebSocket", exchange(socket, "ping", ""), n * 5, 5,
                        "Protocol keepalive; no inference."))  # fmt: skip
    socket.close()
    return rows


# ---------------------------------------------------------------- rate limit row


def rate_limit_row(binary: Path, root: Path, libtorch: str, n: int) -> ProcessResult:
    engine = start_engine(
        binary, root / "ratelimit", libtorch, {"TORCH_RATE_LIMIT_PER_MINUTE": "1"}
    )
    try:
        client = Http(engine.port)
        client.call("GET", "/models", headers=engine.headers)  # spend the one allowed request
        return measure(engine.ps, "E49", "Rate limit reject (429, limit exhausted)", "Rate limiting",
                       op(client, "GET", "/models", auth=engine.headers), n, 3,
                       "Separate engine with TORCH_RATE_LIMIT_PER_MINUTE=1.")  # fmt: skip
    finally:
        terminate(engine.process)


# ---------------------------------------------------------------- acquisition and batching rows


def download_row(binary: Path, root: Path, libtorch: str, runs: int) -> ProcessResult:
    """Local-source acquisition of the 44.6 MB ResNet-18: stage copy, SHA-256 verify, activate.

    Each run is a fresh engine whose model root lacks the asset (an installed asset makes the
    download a no-op), so the job does the full copy and digest every time.
    """
    walls, cpus, peaks, deltas, statuses = [], [], [], [], {}
    for index in range(runs):
        work = root / f"download{index}"
        engine = start_engine(binary, work, libtorch, {})
        try:
            terminate(engine.process)
            installed = work / "models" / RESNET
            source = work / "models" / "src"
            source.mkdir(exist_ok=True)
            shutil.move(str(installed / "asset.bin"), source / "resnet18.pt")
            shutil.rmtree(installed)
            engine = start_engine(binary, work, libtorch, {}, reuse_assets=True)
            client = Http(engine.port)
            body = json.dumps({"source": {"scheme": "local", "path": "src/resnet18.pt"}}).encode()
            from benchlib.process_eval.sampler import RssSampler

            rss0, cpu0 = engine.ps.memory_info().rss, cpu_seconds(engine.ps)
            with RssSampler(engine.ps) as sampler:
                started = time.perf_counter()
                status, reply = client.call(
                    "POST", f"/models/{RESNET}/download", body, "application/json", engine.headers
                )
                state = "?"
                while status == 202 and time.perf_counter() - started < 120:
                    _, raw = client.call("GET", f"/models/{RESNET}/status", headers=engine.headers)
                    state = json.loads(raw).get("data", {}).get("state", "?")
                    if state in {"ready", "failed"}:
                        break
                    time.sleep(0.002)
                walls.append((time.perf_counter() - started) * 1000)
            cpus.append((cpu_seconds(engine.ps) - cpu0) * 1000)
            peaks.append(sampler.peak / MIB)
            deltas.append((sampler.peak - rss0) / MIB)
            label = f"{status} {state}"
            statuses[label] = statuses.get(label, 0) + 1
        finally:
            terminate(engine.process)
    return ProcessResult(
        "E27", f"Model download, local source: {RESNET} (44.6 MB copy + SHA-256 + activate)", "Acquisition",
        runs, statistics.fmean(walls), percentile(walls, 0.5), percentile(walls, 0.95),
        percentile(walls, 0.99), min(walls), max(walls), statistics.fmean(cpus),
        100 * sum(cpus) / sum(walls), 0.0, max(peaks), 0.0, max(deltas), statuses,
        os.getloadavg()[0],
        "POST /models/{id}/download {source: local}, then GET /status polled every 2 ms until the job settles. "
        "https/Hugging Face sources need the network and are not measured.",
    )  # fmt: skip


def batching_row(binary: Path, root: Path, libtorch: str, n: int, warmup: int) -> ProcessResult:
    """E55's 8-client wave with the prepare stage and dynamic batching on."""
    env = {"TORCH_PREPARE_SLOTS": "10", "TORCH_BATCH_MAX": "8", "TORCH_BATCH_WAIT_US": "2000"}
    engine = start_engine(binary, root / "batching", libtorch, env)
    try:
        Http(engine.port).call("POST", f"/models/{RESNET}/load", headers=engine.headers)
        case = next(c for c in cases(n) if c.pid == "E55")
        result = run_case(engine, case, warmup)
    finally:
        terminate(engine.process)
    result.process_id = "E68"
    result.name = "POST /classify ResNet-18, 8 concurrent clients, dynamic batching on"
    result.area = "Batching"
    result.notes = (
        "Same wave as E55 with TORCH_PREPARE_SLOTS=10, TORCH_BATCH_MAX=8, TORCH_BATCH_WAIT_US=2000: "
        "prepare stage + batch gather + one batched forward. Separate engine instance."
    )
    return result


# ---------------------------------------------------------------- stage breakdown (phase B)


STAGE_CASES = ("E50", "E51", "E52", "E53", "E54", "E57", "E58", "E59", "E60", "E61", "E63")


def stage_rows(
    binary: Path, root: Path, libtorch: str, n: int, warmup: int
) -> list[dict[str, Any]]:
    engine = start_engine(
        binary,
        root / "stages",
        libtorch,
        {"RUST_LOG": "info,torviello_engine=debug", "TORCH_PREPARE_SLOTS": "4"},
    )
    rows = []
    try:
        client = Http(engine.port)
        for model in ALL_MODELS:
            client.call("POST", f"/models/{model}/load", headers=engine.headers)
        for case in (c for c in cases(n) if c.pid in STAGE_CASES):
            for _ in range(warmup):
                run_case_once(engine, client, case)
            offset = engine.log.stat().st_size
            walls = []
            for _ in range(case.n):
                started = time.perf_counter()
                run_case_once(engine, client, case)
                walls.append((time.perf_counter() - started) * 1000)
            time.sleep(0.2)
            events = parse_events(engine.log, offset)
            timing = [e for e in events if e.get("event") == "inference_timing"]
            prepare = [e for e in events if e.get("event") == "prepare_done"]
            rows.append({
                "eval_id": case.pid,
                "route": case.path,
                "samples": len(timing),
                "wall_ms_p50": percentile(walls, 0.5),
                "prepare_us_p50": percentile([float(e["micros"]) for e in prepare], 0.5) if prepare else None,
                "wait_us_p50": percentile([float(e["wait_us"]) for e in timing], 0.5) if timing else None,
                "run_us_p50": percentile([float(e["run_us"]) for e in timing], 0.5) if timing else None,
                "run_us_p95": percentile([float(e["run_us"]) for e in timing], 0.95) if timing else None,
            })  # fmt: skip
    finally:
        terminate(engine.process)
    return rows


def run_case_once(engine: Engine, client: Http, case: Case) -> None:
    body, ctype = case.body if case.body else (None, None)
    client.call(case.method, case.path, body, ctype, engine.headers)


def parse_events(log: Path, offset: int) -> list[dict[str, Any]]:
    with log.open("rb") as handle:
        handle.seek(offset)
        lines = handle.read().decode(errors="replace").splitlines()
    events = []
    for line in lines:
        try:
            record = json.loads(line)
        except json.JSONDecodeError:
            continue
        events.append(record.get("fields", {}))
    return events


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
        print(f"host_gate refused: {busy}", flush=True)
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
        print("phase A: lifecycle", flush=True)
        results += lifecycle(args.binary, root, args.libtorch_lib, args.restarts)
        engine = start_engine(args.binary, root / "main", args.libtorch_lib, {})
        try:
            client = Http(engine.port)
            print("phase A: model load/unload", flush=True)
            results += model_rows(engine, client, args.load_cycles)
            for model in ALL_MODELS:
                client.call("POST", f"/models/{model}/load", headers=engine.headers)
            for case in cases(args.n):
                print(f"phase A: {case.pid} {case.name}", flush=True)
                results.append(run_case(engine, case, args.warmup))
            print("phase A: websocket", flush=True)
            results += ws_rows(engine, args.n)
            meta["rss_all_models_loaded_mib"] = engine.ps.memory_info().rss / MIB
            meta["threads_all_models_loaded"] = engine.ps.num_threads()
            meta["descendant_pids"] = len(descendants(engine.process.pid))
        finally:
            terminate(engine.process)
            shutil.copyfile(root / "main" / "engine.log", args.out / "engine-phase-a.log")
        print("phase A: rate limit", flush=True)
        results.append(rate_limit_row(args.binary, root, args.libtorch_lib, args.n))
        print("phase A: download (local source)", flush=True)
        results.append(download_row(args.binary, root, args.libtorch_lib, args.restarts))
        print("phase A: dynamic batching", flush=True)
        results.append(batching_row(args.binary, root, args.libtorch_lib, args.n, args.warmup))
        print("phase B: stage breakdown (debug logs)", flush=True)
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
    print(f"wrote {args.out / 'results.json'}", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
