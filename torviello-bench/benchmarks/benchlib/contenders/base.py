# Copyright (c) 2026 Torviello.
"""What every contender implements, and the shared process plumbing (FR1, FR2)."""

from __future__ import annotations

import http.client
import os
import signal
import socket
import subprocess
import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import Protocol

from benchlib.paths import REPO_ROOT

BUDGET_CORES = 2  # model-work cores per contender (like a 2 vCPU container)
MEMORY_BUDGET_BYTES = 4 * 2**30  # resident memory per contender (4 GiB)


@dataclass(frozen=True)
class Config:
    """Compute budget split: `workers` concurrent inferences x `threads` per inference."""

    workers: int
    threads: int
    adaptive: bool = False  # the threads are a pool shared by the requests in flight

    def within_budget(self, budget: int = BUDGET_CORES) -> bool:
        if self.adaptive:
            return self.threads <= budget
        return self.workers * self.threads <= budget


class OverBudget(ValueError):
    """F8: a contender was configured with more compute than the shared budget."""


@dataclass
class Handle:
    name: str
    port: int
    process: subprocess.Popen[bytes]
    log_path: Path
    ready_ms: float
    extra_pids: list[int]
    headers: dict[str, str] = field(default_factory=dict, repr=False)  # sent with every request

    @property
    def base_url(self) -> str:
        return f"http://127.0.0.1:{self.port}"

    def pids(self) -> list[int]:
        return [self.process.pid, *self.extra_pids]


class Contender(Protocol):
    id: str
    name: str
    kind: str
    role: str

    def version(self) -> str: ...
    def start(self, workdir: Path, config: Config, models: list[str]) -> Handle: ...
    def stop(self, handle: Handle) -> None: ...


def free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
        sock.bind(("127.0.0.1", 0))
        return int(sock.getsockname()[1])


def check_budget(config: Config) -> None:
    if not config.within_budget():
        raise OverBudget(
            f"{config.workers} workers x {config.threads} threads exceeds {BUDGET_CORES} cores"
        )


def wait_live(port: int, path: str, timeout_s: float, method: str = "GET") -> float:
    """Milliseconds until `path` answers 200, or TimeoutError."""
    started = time.perf_counter()
    while time.perf_counter() - started < timeout_s:
        connection = http.client.HTTPConnection("127.0.0.1", port, timeout=2)
        try:
            connection.request(method, path)
            if connection.getresponse().status == 200:
                return (time.perf_counter() - started) * 1000
        except OSError:
            pass
        finally:
            connection.close()
        time.sleep(0.05)
    raise TimeoutError(f"port {port} {path} not ready within {timeout_s}s")


def spawn(
    command: list[str], env: dict[str, str], log_path: Path, cwd: Path | None = None
) -> subprocess.Popen[bytes]:
    environment = os.environ.copy()
    environment.update(env)
    log = log_path.open("wb")
    return subprocess.Popen(  # noqa: S603
        command,
        cwd=cwd or REPO_ROOT,
        env=environment,
        stdout=log,
        stderr=subprocess.STDOUT,
        start_new_session=True,
    )


def terminate(process: subprocess.Popen[bytes], grace_s: float = 5.0) -> None:
    """Stop the process group, then verify nothing is left."""
    if process.poll() is None:
        try:
            os.killpg(process.pid, signal.SIGTERM)
        except ProcessLookupError:
            return
        try:
            process.wait(grace_s)
        except subprocess.TimeoutExpired:
            os.killpg(process.pid, signal.SIGKILL)
            process.wait(grace_s)


def listener_free(port: int) -> bool:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
        return sock.connect_ex(("127.0.0.1", port)) != 0


def descendants(pid: int) -> list[int]:
    """The process and every child below it, for memory accounting."""
    table = subprocess.run(  # noqa: S603
        ["/bin/ps", "-A", "-o", "pid=,ppid="], check=False, capture_output=True, text=True
    ).stdout
    children: dict[int, list[int]] = {}
    for line in table.splitlines():
        child, parent = (int(value) for value in line.split())
        children.setdefault(parent, []).append(child)
    found, stack = [], [pid]
    while stack:
        current = stack.pop()
        found.append(current)
        stack.extend(children.get(current, []))
    return found
