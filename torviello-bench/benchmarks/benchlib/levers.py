# Copyright (c) 2026 Torviello.
"""Engine lever arms (ticket 0065) and the quiet-host wait of the lever launcher."""

from __future__ import annotations

import logging
import os
import subprocess
import time
from collections.abc import Callable
from pathlib import Path
from typing import Any

from benchlib import hostgate
from benchlib.contenders.base import Config
from benchlib.paths import CARGO, DEFAULT_BINARY, GIT, REPO_ROOT

LOG = logging.getLogger(__name__)
# Own target dirs inside the git-ignored target/ so the plain release binary is never overwritten.
TARGET_ROOT = REPO_ROOT / "torviello-engine/target"
MIMALLOC_TARGET = TARGET_ROOT / "mimalloc"
MIMALLOC_BINARY = MIMALLOC_TARGET / "release/torviello-engine"
# arm -> cargo features of its own binary; every other arm runs the plain release binary.
ARM_FEATURES = {
    "mimalloc": "torchscript,mimalloc",
    "freeze": "torchscript,freeze-shim",
    "onnx": "torchscript,onnx",
}
# Env names an arm depends on: a binary built before the lever existed ignores them silently
# (the 2026-12-07 stale-binary defect), so each name must be present in the binary itself.
REQUIRED_ENV = {
    "prep": ("TORCH_PREPARE_SLOTS",),
    "layout": ("TORCH_INPUT_LAYOUT",),
    "batch": ("TORCH_PREPARE_SLOTS", "TORCH_BATCH_MAX", "TORCH_BATCH_WAIT_US"),
    "freeze": ("TORCH_FREEZE_AT_LOAD",),
    "omp": (),
    "mimalloc": (),
    "onnx": (),
}
BATCH_MAX, BATCH_WAIT_US = 4, 2000
BUILD_TIMEOUT_S = 20 * 60  # clean-build wall-clock limit
POLL_S = 60
LIBTORCH = Path(os.environ.get("LIBTORCH", Path.home() / ".cache/torviello/libtorch/torch"))


def arm_binary(variant: str | None) -> Path:
    """The binary a lever arm runs: its own build, or the plain release binary."""
    if variant in ARM_FEATURES:
        return TARGET_ROOT / variant / "release/torviello-engine"
    return REPO_ROOT / DEFAULT_BINARY


class QuietTimeout(RuntimeError):
    """The host did not become quiet within the allowed wait."""


def arm_env(variant: str | None, config: Config) -> dict[str, str]:
    """Extra environment of a lever arm; everything else is identical to plain `engine`."""
    if variant == "prep":
        return {"TORCH_PREPARE_SLOTS": str(config.workers)}  # slots = the tuned permits
    if variant == "omp":
        return {"OMP_WAIT_POLICY": "ACTIVE"}  # spike 2026-12-07: 1.13x, inconclusive under load
    if variant == "layout":
        return {"TORCH_INPUT_LAYOUT": "channels_last"}
    if variant == "batch":  # lane B; micro-batching needs prepare slots > 0
        return {
            "TORCH_PREPARE_SLOTS": str(config.workers),
            "TORCH_BATCH_MAX": str(BATCH_MAX),
            "TORCH_BATCH_WAIT_US": str(BATCH_WAIT_US),
        }
    if variant == "freeze":
        return {"TORCH_FREEZE_AT_LOAD": "true"}
    return {}  # mimalloc and onnx differ by their binary (and onnx by its asset), not by env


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


def _cargo(
    label: str,
    root: Path,
    args: list[str],
    run: Callable[..., Any],
    cargo_running: Callable[[], bool],
    env: dict[str, str] | None = None,
) -> tuple[bool, str]:
    """One nice -n 10, -j 2, --locked release build; `(ok, reason)`, never more than one cargo."""
    engine = root / "torviello-engine"
    for name in ("Cargo.lock", "Cargo.toml"):
        if not (engine / name).exists():
            return False, f"{label} build skipped: {engine / name} is missing (--locked needs it)"
    if cargo_running():
        return False, f"{label} build skipped: another cargo is running (one cargo at a time)"
    command = ["nice", "-n", "10", CARGO, "build", "--release", "--locked", "-j", "2", *args]
    extra = {"env": {**os.environ, **env}} if env else {}
    try:
        done = run(command, cwd=engine, check=False, timeout=BUILD_TIMEOUT_S, **extra)
    except subprocess.TimeoutExpired:
        return False, f"{label} build skipped: exceeded {BUILD_TIMEOUT_S}s"
    if done.returncode != 0:
        return False, f"{label} build skipped: cargo exited {done.returncode}"
    return True, ""


def build_arm(
    variant: str,
    root: Path = REPO_ROOT,
    run: Callable[..., Any] = subprocess.run,
    cargo_running: Callable[[], bool] = _cargo_running,
    libtorch: Path = LIBTORCH,
) -> tuple[Path | None, str]:
    """Build the engine with the arm's features into its own target dir.

    Returns `(binary, message)`; `binary` is None, with the reason, when the build is skipped.
    """
    env = None
    if variant == "freeze":  # the shim compiles against libtorch headers
        if not libtorch.is_dir():
            return None, f"freeze build skipped: LIBTORCH not found at {libtorch}"
        env = {"LIBTORCH": str(libtorch)}
    target = root / arm_binary(variant).relative_to(REPO_ROOT).parents[1]
    args = ["--no-default-features", "--features", ARM_FEATURES[variant],
            "--target-dir", str(target)]  # fmt: skip
    ok, reason = _cargo(variant, root, args, run, cargo_running, env)
    if not ok:
        return None, reason
    binary = target / "release/torviello-engine"
    if not binary.exists():
        return None, f"{variant} build skipped: {binary} not produced"
    return binary, f"{variant} binary built"


def build_mimalloc(
    root: Path = REPO_ROOT,
    run: Callable[..., Any] = subprocess.run,
    cargo_running: Callable[[], bool] = _cargo_running,
) -> tuple[Path | None, str]:
    return build_arm("mimalloc", root, run, cargo_running)


def newest_engine_change(root: Path = REPO_ROOT) -> float:
    """Newest mtime of any engine source, manifest or lockfile, or of the newest engine commit."""
    engine = root / "torviello-engine"
    files = [engine / "Cargo.toml", engine / "Cargo.lock"]
    for part in ("services", "crates"):
        files += [p for p in (engine / part).rglob("*") if "target" not in p.parts]
    times = [p.stat().st_mtime for p in files if p.is_file()]
    done = subprocess.run(  # noqa: S603
        [GIT, "log", "-1", "--format=%ct", "--", "torviello-engine"],
        cwd=root, capture_output=True, text=True, check=False,
    )  # fmt: skip
    if done.returncode == 0 and done.stdout.strip():
        times.append(float(done.stdout))
    return max(times, default=0.0)


def build_plain(
    root: Path = REPO_ROOT,
    run: Callable[..., Any] = subprocess.run,
    cargo_running: Callable[[], bool] = _cargo_running,
    newest: Callable[[Path], float] = newest_engine_change,
) -> tuple[Path, str]:
    """Rebuild the plain release binary when it is missing or older than the engine sources."""
    binary = root / DEFAULT_BINARY
    if binary.exists() and binary.stat().st_mtime >= newest(root):
        return binary, "plain binary up to date"
    args = ["--no-default-features", "--features", "torchscript", "-p", "torviello-engine"]
    ok, reason = _cargo("plain", root, args, run, cargo_running)
    if not ok:
        return binary, reason.replace("skipped", "failed; the binary may be stale")
    return binary, "plain binary built"


def missing_env_names(binary: Path, names: tuple[str, ...] | list[str]) -> list[str]:
    """Names absent from the binary's bytes; an env var the binary never reads measures nothing."""
    data = binary.read_bytes()
    return [name for name in names if name.encode() not in data]


def prepare_arms(
    arms: list[str],
    root: Path = REPO_ROOT,
    run: Callable[..., Any] = subprocess.run,
    cargo_running: Callable[[], bool] = _cargo_running,
    newest: Callable[[Path], float] = newest_engine_change,
) -> tuple[list[str], list[str]]:
    """Build the plain binary and each arm's own binary, then refuse arms that cannot measure.

    Returns `(kept arm ids, messages)`, built one cargo at a time, before any tuning.
    """
    _, message = build_plain(root, run, cargo_running, newest)
    messages = [message]
    kept = []
    for arm in arms:
        variant = arm.removeprefix("engine-")
        if variant in ARM_FEATURES:
            binary, message = build_arm(variant, root, run, cargo_running)
            messages.append(message)
            if binary is None:
                continue
        else:
            binary = root / arm_binary(variant).relative_to(REPO_ROOT)
        try:
            missing = missing_env_names(binary, REQUIRED_ENV[variant])
        except FileNotFoundError:
            messages.append(f"{arm} refused: binary {binary} does not exist")
            continue
        if missing:
            messages.append(
                f"{arm} refused: {binary} lacks {', '.join(missing)}; rebuild it, "
                "an arm must not silently measure nothing"
            )
            continue
        kept.append(arm)
    return kept, messages
