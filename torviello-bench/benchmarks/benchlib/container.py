# Copyright (c) 2026 Torviello.
"""The capped Linux lane: the same harness inside Docker with kernel-enforced caps (FR5, FR6)."""

from __future__ import annotations

import subprocess  # noqa: S404
import sys
from dataclasses import dataclass
from pathlib import Path

from benchlib.contenders.base import BUDGET_CORES, MEMORY_BUDGET_BYTES
from benchlib.paths import REPO_ROOT

CGROUP = Path("/sys/fs/cgroup")
IMAGE = "torviello-bench-lane:local"
DOCKERFILE = REPO_ROOT / "torviello-bench/benchmarks/container/Dockerfile"
DOCKER = "/usr/local/bin/docker"
LANE_LABEL = "Linux container, 2 vCPU, 4 GiB (kernel-enforced)"


class CapMismatch(RuntimeError):
    """The cgroup limits are not the ones the lane promises: the run is invalid (F11, F12)."""


@dataclass(frozen=True)
class Caps:
    cpus: float
    memory_bytes: int


def parse_cpu_max(text: str) -> float:
    """`cpu.max` is `<quota> <period>`; `max` means no limit."""
    quota, period = text.split()
    return float("inf") if quota == "max" else int(quota) / int(period)


def parse_memory_max(text: str) -> int:
    value = text.strip()
    return 2**63 if value == "max" else int(value)


def read_caps(root: Path = CGROUP) -> Caps:
    return Caps(
        parse_cpu_max((root / "cpu.max").read_text(encoding="utf-8")),
        parse_memory_max((root / "memory.max").read_text(encoding="utf-8")),
    )


def check_caps(
    caps: Caps, want_cpus: int = BUDGET_CORES, want_memory: int = MEMORY_BUDGET_BYTES
) -> None:
    problems = []
    if caps.cpus != want_cpus:
        problems.append(f"cpus {caps.cpus} != {want_cpus}")
    if caps.memory_bytes != want_memory:
        problems.append(f"memory {caps.memory_bytes} != {want_memory}")
    if problems:
        raise CapMismatch("; ".join(problems))


def docker_run_args(report: str, cpus: int = BUDGET_CORES, memory_gib: int = 4) -> list[str]:
    """`--memory-swap` equals `--memory` so the container cannot hide behind swap."""
    out = REPO_ROOT / "torviello-bench/evaluations/reports"
    return [
        DOCKER, "run", "--rm", f"--cpus={cpus}", f"--memory={memory_gib}g",
        f"--memory-swap={memory_gib}g", "-e", "BENCH_LANE=container",
        "-v", f"{out}:/work/torviello-bench/evaluations/reports", IMAGE,
        "--report", f"{report}-container",
    ]  # fmt: skip


def build_image() -> None:
    command = [DOCKER, "build", "-f", str(DOCKERFILE), "-t", IMAGE, str(REPO_ROOT)]
    subprocess.run(command, check=True)  # noqa: S603


def run_lane(report: str, steps: list[str]) -> None:
    """Run each step in its own capped container; the cap check always runs first."""
    for step in ("cap-check", *steps):
        command = docker_run_args(report)
        command.append(step)
        done = subprocess.run(command, check=False)  # noqa: S603
        if done.returncode != 0:
            sys.exit(f"container step {step} failed with {done.returncode}")
