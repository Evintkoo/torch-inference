# Copyright (c) 2026 Torviello.
"""Start an engine process and talk to it over HTTP (loopback only)."""

from __future__ import annotations

import http.client
import subprocess
import time
from collections.abc import Callable
from dataclasses import dataclass, field
from pathlib import Path

import psutil

from benchlib import engine_assets
from benchlib.contenders.base import free_port, spawn, wait_live
from benchlib.paths import DEFAULT_CONFIG, REPO_ROOT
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
