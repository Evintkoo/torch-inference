# Copyright (c) 2026 Torviello.
"""C4 LitServe (Lightning AI), serving the shared pipelines through a raw-body LitSpec."""

from __future__ import annotations

import os
import signal
import time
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
PROJECT = BENCHMARKS / "contenders" / "litserve_app"
SHARED = BENCHMARKS / "contenders" / "_shared"


class LitServe:
    kind = "server"

    def __init__(self, runtime: str = "torch") -> None:
        self.runtime = runtime
        self.id = "litserve"
        self.name = "LitServe"
        self.role = "rival"

    def version(self) -> str:
        try:
            return f"litserve {metadata.version('litserve')}"
        except metadata.PackageNotFoundError:
            return "litserve (resolved in the contender environment)"

    def configure(self, **_options: object) -> None:
        """All five routes share one worker pool at their own paths; nothing to select."""

    def path_for(self, route: str) -> str:
        return route

    def start(self, workdir: Path, config: Config, models: list[str]) -> Handle:
        check_budget(config)
        port = free_port()
        command = ["uv", "run", "--project", str(PROJECT), "python", "server.py"]
        env = {
            "PYTHONPATH": str(SHARED),
            "BENCH_RUNTIME": self.runtime,
            "BENCH_THREADS": str(config.threads),
            "BENCH_MODELS": ",".join(models),
            "BENCH_WORKERS": str(config.workers),
            "BENCH_PORT": str(port),
        }
        log = workdir / f"{self.id}.log"
        process = spawn(command, env, log, cwd=PROJECT)
        try:
            ready = wait_live(port, "/health", 180)
        except TimeoutError:
            terminate(process)
            raise
        return Handle(self.id, port, process, log, ready, [])

    def stop(self, handle: Handle) -> None:
        """SIGTERM the group, then wait for LitServe's spawned workers to leave it, else SIGKILL.

        `terminate` returns when `uv` exits, but LitServe's API server and workers drain after
        that, so the group is polled until it is empty.
        """
        terminate(handle.process)
        group = handle.process.pid
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline and _group_alive(group):
            time.sleep(0.1)
        if _group_alive(group):
            os.killpg(group, signal.SIGKILL)
            while _group_alive(group):
                time.sleep(0.1)


# macOS answers EPERM for a group that holds only zombies
GROUP_GONE = (ProcessLookupError, PermissionError)


def _group_alive(group: int) -> bool:
    try:
        os.killpg(group, 0)
    except GROUP_GONE:
        return False
    return True
