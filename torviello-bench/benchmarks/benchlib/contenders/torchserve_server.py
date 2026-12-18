# Copyright (c) 2026 Torviello.
"""C2 TorchServe: the Java front end plus Python workers, one model per route.

TorchServe cannot serve `/classify`; a model is reachable at `/predictions/<name>`, so the
adapter exposes `path_for(route)` and the harness posts there.

Idle models: `start` registers only the routes whose models appear in `models` (all five when
the list is empty), each with `Config.workers` workers. A registered model that gets no
traffic costs memory, not CPU, so the compute budget holds per active route.
"""

from __future__ import annotations

import contextlib
import http.client
import json
import os
import shutil
import socket
import subprocess
import time
from importlib import metadata
from pathlib import Path

from benchlib import workloads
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
PROJECT = BENCHMARKS / "contenders" / "torchserve_app"
SHARED = BENCHMARKS / "contenders" / "_shared"
JAVA_HOME = os.environ.get(
    "JAVA_HOME", "/opt/homebrew/opt/openjdk@17/libexec/openjdk.jdk/Contents/Home"
)
UV = shutil.which("uv") or "uv"
PROBE_ERRORS = (OSError, ValueError, IndexError)
ROUTES = ("classify", "detect", "infer", "stt", "tts")
READY_TIMEOUT_S = 300
MAX_BODY = 64 * 1024 * 1024


def _free_block(size: int) -> int:
    """First port of `size` consecutive free loopback ports (workers listen on a range)."""
    for base in range(21000, 29000, size):
        with contextlib.ExitStack() as stack:
            try:
                for port in range(base, base + size):
                    sock = stack.enter_context(socket.socket())
                    sock.bind(("127.0.0.1", port))
            except OSError:
                continue
            return base
    raise RuntimeError("no free port block for TorchServe workers")


def _routes_for(models: list[str]) -> list[str]:
    wanted = {w.route.lstrip("/") for w in workloads.WORKLOADS if w.model_id in models}
    return [route for route in ROUTES if route in wanted] or list(ROUTES)


class TorchServe:
    id = "torchserve"
    name = "TorchServe"
    kind = "server"
    role = "rival"

    def version(self) -> str:
        try:
            return f"torchserve {metadata.version('torchserve')}"
        except metadata.PackageNotFoundError:
            pass
        out = subprocess.run(  # noqa: S603
            [UV, "run", "--project", str(PROJECT), "python", "-c",
             "import sys; from importlib import metadata; "
             "sys.stdout.write(metadata.version('torchserve'))"],
            check=True, capture_output=True, text=True,
        ).stdout  # fmt: skip
        return f"torchserve {out.strip()}"

    @staticmethod
    def path_for(route: str) -> str:
        return f"/predictions/{route.lstrip('/')}"

    def _properties(self, workdir: Path, config: Config, routes: list[str], ports) -> str:
        worker_base = _free_block(64)
        entry = {
            route: {
                "1.0": {
                    "defaultVersion": True,
                    "marName": f"{route}.mar",
                    "minWorkers": config.workers,
                    "maxWorkers": config.workers,
                    "batchSize": 1,
                    "maxBatchDelay": 1,
                    "responseTimeout": 120,
                }
            }
            for route in routes
        }
        lines = [
            f"inference_address=http://127.0.0.1:{ports[0]}",
            f"management_address=http://127.0.0.1:{ports[1]}",
            f"metrics_address=http://127.0.0.1:{ports[2]}",
            f"grpc_inference_port={ports[3]}",
            f"grpc_management_port={ports[4]}",
            f"initial_worker_port={worker_base}",
            f"initial_distribution_port={worker_base + 32}",
            f"model_store={workdir / 'model_store'}",
            "load_models=" + ",".join(f"{route}.mar" for route in routes),
            "models=" + json.dumps(entry, separators=(",", ":")),
            "disable_token_authorization=true",
            "enable_envvars_config=true",
            "install_py_dep_per_model=false",
            f"default_workers_per_model={config.workers}",
            "number_of_netty_threads=2",
            "netty_client_threads=2",
            "job_queue_size=1000",
            f"max_request_size={MAX_BODY}",
            f"max_response_size={MAX_BODY}",
            "async_logging=true",
            "enable_metrics_api=false",
            "vmargs=-Xmx512m -XX:+UseSerialGC -XX:+ExitOnOutOfMemoryError",
        ]
        return "\n".join(lines) + "\n"

    def _archive(self, workdir: Path, routes: list[str], env: dict[str, str]) -> None:
        store = workdir / "model_store"
        store.mkdir(parents=True, exist_ok=True)
        subprocess.run(  # noqa: S603
            [UV, "run", "--project", str(PROJECT), "python", str(PROJECT / "archive_models.py"),
             str(store), *routes],
            check=True, cwd=workdir, env={**os.environ, **env}, capture_output=True,
        )  # fmt: skip

    def _wait_workers(self, port: int, routes: list[str], workers: int, process) -> None:
        deadline = time.perf_counter() + READY_TIMEOUT_S
        pending = set(routes)
        while pending and time.perf_counter() < deadline:
            if process.poll() is not None:
                raise RuntimeError("torchserve exited while loading models")
            for route in sorted(pending):
                if self._ready_workers(port, route) >= workers:
                    pending.discard(route)
            time.sleep(0.2)
        if pending:
            raise TimeoutError(f"torchserve workers not ready: {sorted(pending)}")

    @staticmethod
    def _ready_workers(port: int, route: str) -> int:
        connection = http.client.HTTPConnection("127.0.0.1", port, timeout=3)
        try:
            connection.request("GET", f"/models/{route}")
            response = connection.getresponse()
            body = response.read()
            if response.status != 200:
                return 0
            workers = json.loads(body)[0].get("workers", [])
            return sum(1 for worker in workers if worker.get("status") == "READY")
        except PROBE_ERRORS:
            return 0
        finally:
            connection.close()

    def start(self, workdir: Path, config: Config, models: list[str]) -> Handle:
        check_budget(config)
        routes = _routes_for(models)
        ports = tuple(free_port() for _ in range(5))
        logs = workdir / "ts_logs"
        scratch = workdir / "tmp"
        logs.mkdir(parents=True, exist_ok=True)
        scratch.mkdir(parents=True, exist_ok=True)
        env = {
            "PYTHONPATH": os.pathsep.join([str(SHARED), str(BENCHMARKS)]),
            "BENCH_THREADS": str(config.threads),
            "JAVA_HOME": JAVA_HOME,
            "TS_DECODE_INPUT_REQUEST": "false",
            "LOG_LOCATION": str(logs),
            "METRICS_LOCATION": str(logs),
            "TEMP": str(scratch),
            "TMPDIR": str(scratch),
        }
        self._archive(workdir, routes, env)
        properties = workdir / "config.properties"
        properties.write_text(self._properties(workdir, config, routes, ports), encoding="utf-8")
        command = [
            UV, "run", "--project", str(PROJECT), "torchserve", "--start", "--foreground",
            "--ncs", "--ts-config", str(properties), "--model-store", str(workdir / "model_store"),
        ]  # fmt: skip
        log = workdir / f"{self.id}.log"
        started = time.perf_counter()
        process = spawn(command, env, log, cwd=workdir)
        handle = Handle(self.id, ports[0], process, log, 0.0, [])
        try:
            wait_live(ports[0], "/ping", READY_TIMEOUT_S)
            self._wait_workers(ports[1], routes, config.workers, process)
        except BaseException:
            terminate(process)
            raise
        handle.ready_ms = (time.perf_counter() - started) * 1000
        return handle

    def stop(self, handle: Handle) -> None:
        terminate(handle.process)
