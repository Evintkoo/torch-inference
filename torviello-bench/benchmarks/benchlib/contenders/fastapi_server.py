# Copyright (c) 2026 Torviello.
"""C1 FastAPI + torch.jit and C3 FastAPI + ONNX Runtime, both served by uvicorn."""

from __future__ import annotations

from importlib import metadata
from pathlib import Path

from benchlib.contenders.base import (
    Config,
    Handle,
    check_budget,
    free_port,
    spawn,
    terminate,
    wait_live,
)

BENCHMARKS = Path(__file__).resolve().parents[2]
PROJECT = BENCHMARKS / "contenders" / "fastapi_app"
SHARED = BENCHMARKS / "contenders" / "_shared"


class FastApiServer:
    kind = "server"

    def __init__(self, runtime: str) -> None:
        self.runtime = runtime
        self.id = f"fastapi-{runtime}"
        self.name = {
            "torch": "FastAPI + torch",
            "ort": "FastAPI + ONNX Runtime",
            "ort-coreml": "FastAPI + ONNX Runtime (CoreML)",
        }[runtime]
        self.role = "accelerator" if runtime == "ort-coreml" else "rival"

    def version(self) -> str:
        try:
            return f"fastapi {metadata.version('fastapi')}"
        except metadata.PackageNotFoundError:
            return "fastapi (resolved in the contender environment)"

    def start(self, workdir: Path, config: Config, models: list[str]) -> Handle:
        check_budget(config)
        port = free_port()
        command = [
            "uv", "run", "--project", str(PROJECT), "python", "-m", "uvicorn", "server:app",
            "--host", "127.0.0.1", "--port", str(port), "--workers", str(config.workers),
            "--log-level", "warning", "--no-access-log",
        ]  # fmt: skip
        env = {
            "PYTHONPATH": str(SHARED),
            "BENCH_RUNTIME": self.runtime,
            "BENCH_THREADS": str(config.threads),
            "BENCH_MODELS": ",".join(models),
        }
        log = workdir / f"{self.id}.log"
        process = spawn(command, env, log, cwd=PROJECT)
        ready = wait_live(port, "/health/live", 180)
        return Handle(self.id, port, process, log, ready, [])

    def stop(self, handle: Handle) -> None:
        terminate(handle.process)
