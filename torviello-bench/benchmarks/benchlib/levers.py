# Copyright (c) 2026 Torviello.
"""Engine lever arms (ticket 0065) and the quiet-host wait of the lever launcher."""

from __future__ import annotations

import logging
import subprocess
import time
from collections.abc import Callable
from pathlib import Path
from typing import Any

from benchlib import hostgate
from benchlib.contenders.base import Config
from benchlib.paths import CARGO, REPO_ROOT

LOG = logging.getLogger(__name__)
# Inside the git-ignored target/ so the plain release binary is never overwritten.
MIMALLOC_TARGET = REPO_ROOT / "torviello-engine/target/mimalloc"
MIMALLOC_BINARY = MIMALLOC_TARGET / "release/torviello-engine"
BUILD_TIMEOUT_S = 20 * 60  # clean-build wall-clock limit
POLL_S = 60


class QuietTimeout(RuntimeError):
    """The host did not become quiet within the allowed wait."""


def arm_env(variant: str | None, config: Config) -> dict[str, str]:
    """Extra environment of a lever arm; everything else is identical to plain `engine`."""
    if variant == "prep":
        return {"TORCH_PREPARE_SLOTS": str(config.workers)}  # slots = the tuned permits
    if variant == "omp":
        return {"OMP_WAIT_POLICY": "ACTIVE"}  # spike 2026-12-07: 1.13x, inconclusive under load
    return {}


def wait_until_quiet(
    limits: hostgate.HostLimits,
    max_wait_s: float,
    check: Callable[[hostgate.HostLimits], dict[str, Any]] = hostgate.check,
    sleep: Callable[[float], None] = time.sleep,
    clock: Callable[[], float] = time.monotonic,
) -> dict[str, Any]:
    """Poll the host gate every POLL_S seconds, logging each poll, until it passes."""
    deadline = clock() + max_wait_s
    while True:
        try:
            host = check(limits)
        except hostgate.HostBusy as busy:
            LOG.info("quiet_poll busy: %s", busy)
            if clock() >= deadline:
                raise QuietTimeout(f"host not quiet after {max_wait_s:.0f}s: {busy}") from None
            sleep(POLL_S)
        else:
            LOG.info(
                "quiet_poll quiet: load1=%s cpu_busy=%s",
                host.get("load1"),
                host.get("cpu_busy_pct"),
            )
            return host


def _cargo_running() -> bool:
    return subprocess.run(["/usr/bin/pgrep", "-x", "cargo"], check=False).returncode == 0  # noqa: S603


def build_mimalloc(
    root: Path = REPO_ROOT,
    run: Callable[..., Any] = subprocess.run,
    cargo_running: Callable[[], bool] = _cargo_running,
) -> tuple[Path | None, str]:
    """Build the engine with `--features mimalloc` into its own target dir.

    Returns `(binary, message)`; `binary` is None, with the reason, when the build is skipped.
    """
    engine = root / "torviello-engine"
    for name in ("Cargo.lock", "Cargo.toml"):
        if not (engine / name).exists():
            return (
                None,
                f"mimalloc build skipped: {engine / name} is missing (--locked needs it)",
            )
    if cargo_running():
        return (
            None,
            "mimalloc build skipped: another cargo is running (one cargo at a time)",
        )
    target = root / MIMALLOC_TARGET.relative_to(REPO_ROOT)
    command = [
        "nice", "-n", "10", CARGO, "build", "--release", "--locked", "-j", "2",
        "--no-default-features", "--features", "torchscript,mimalloc",
        "--target-dir", str(target),
    ]  # fmt: skip
    try:
        done = run(command, cwd=engine, check=False, timeout=BUILD_TIMEOUT_S)
    except subprocess.TimeoutExpired:
        return None, f"mimalloc build skipped: exceeded {BUILD_TIMEOUT_S}s"
    if done.returncode != 0:
        return None, f"mimalloc build skipped: cargo exited {done.returncode}"
    binary = target / "release/torviello-engine"
    if not binary.exists():
        return None, f"mimalloc build skipped: {binary} not produced"
    return binary, "mimalloc binary built"
