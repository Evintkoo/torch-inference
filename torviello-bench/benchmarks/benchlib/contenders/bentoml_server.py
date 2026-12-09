# Copyright (c) 2026 Torviello.
"""C5 BentoML 1.4: `bentoml serve` with a raw ASGI app mounted at "/" (same paths as the engine)."""

from __future__ import annotations

import os
import re
import signal
import subprocess
import time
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
PROJECT = BENCHMARKS / "contenders" / "bentoml_app"
SHARED = BENCHMARKS / "contenders" / "_shared"


class Bento:
    id = "bentoml"
    name = "BentoML"
    kind = "server"
    role = "rival"

    def __init__(self, runtime: str = "torch") -> None:
        self.runtime = runtime

    def version(self) -> str:
        """The bentoml version pinned in the contender lock (the venv is not this process's)."""
        lock = (PROJECT / "uv.lock").read_text()
        match = re.search(r'name = "bentoml"\nversion = "([^"]+)"', lock)
        return f"bentoml {match.group(1)}" if match else "bentoml (unresolved)"

    def path_for(self, route: str) -> str:
        return route

    def start(self, workdir: Path, config: Config, models: list[str]) -> Handle:
        check_budget(config)
        port = free_port()
        home = workdir / "bentoml-home"
        home.mkdir(parents=True, exist_ok=True)
        command = [
            "uv", "run", "--project", str(PROJECT), "bentoml", "serve", "service:Torviello",
            "--working-dir", str(PROJECT), "--port", str(port), "--host", "127.0.0.1", "--quiet",
        ]  # fmt: skip
        env = {
            "PYTHONPATH": str(SHARED),
            "BENTOML_HOME": str(home),
            "BENTOML_DO_NOT_TRACK": "True",
            "BENTOML_DISABLE_USAGE_STATS": "True",
            "BENCH_RUNTIME": self.runtime,
            "BENCH_THREADS": str(config.threads),
            "BENCH_MODELS": ",".join(models),
            "BENCH_WORKERS": str(config.workers),
        }
        log = workdir / f"{self.id}.log"
        process = spawn(command, env, log, cwd=PROJECT)
        try:
            ready = wait_live(port, "/health/live", 240)
        except TimeoutError:
            self.stop(Handle(self.id, port, process, log, 0.0, []))
            raise
        return Handle(self.id, port, process, log, ready, _descendants(process.pid))

    def stop(self, handle: Handle) -> None:
        """Circus (BentoML's supervisor) puts the arbiter and workers in their own sessions, so a
        process-group signal misses them: sweep every recorded descendant pid as well."""
        leftovers = sorted({*handle.extra_pids, *_descendants(handle.process.pid)})
        terminate(handle.process)
        deadline = time.monotonic() + 10
        while time.monotonic() < deadline and any(_alive(pid) for pid in leftovers):
            time.sleep(0.1)
        for pid in leftovers:
            if _alive(pid):
                _kill(pid)


def _descendants(pid: int) -> list[int]:
    from benchlib.contenders.base import descendants

    return [found for found in descendants(pid) if found != pid]


def _alive(pid: int) -> bool:
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    state = subprocess.run(  # noqa: S603
        ["/bin/ps", "-o", "stat=", "-p", str(pid)], check=False, capture_output=True, text=True
    ).stdout.strip()
    return bool(state) and not state.startswith("Z")


def _kill(pid: int) -> None:
    try:
        os.kill(pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
