# Copyright (c) 2026 Torviello.
"""Device axis of the benchmark harness (ticket 0003, FR4, NFR1).

Accelerator numbers are evidence only when they come from an isolated runner,
so a non-CPU device refuses to run unless the runner declares
``ACCEL_ISOLATED=1``. The harness never benchmarks a silent CPU fallback: the
engine is started with ``accelerator_fallback = "fail"`` and the readiness
response must report the requested device as selected.
"""

from __future__ import annotations

import re
import threading
from collections.abc import Mapping, Sequence
from pathlib import Path
from typing import Any

DEVICES = ("cpu", "metal", "vulkan")
ISOLATED_ENV = "ACCEL_ISOLATED"
CPU_PROFILE = "minimal-cpu-torchscript"
VRAM_GLOB = "card*/device/mem_info_vram_used"
DRM_ROOT = Path("/sys/class/drm")


class NotIsolatedError(RuntimeError):
    """An accelerator benchmark was started outside an isolated runner."""


class DeviceFallbackError(RuntimeError):
    """The engine did not select the requested device."""


class DeviceMemoryUnavailableError(RuntimeError):
    """No device-memory source exists on this host."""


def _check_device(device: str) -> None:
    if device not in DEVICES:
        raise ValueError(f"unsupported device {device!r}; expected one of {DEVICES}")


def require_isolated(device: str, environ: Mapping[str, str]) -> None:
    """Refuse accelerator runs outside an isolated runner (NFR1)."""
    _check_device(device)
    if device != "cpu" and environ.get(ISOLATED_ENV) != "1":
        raise NotIsolatedError(
            f"{device} benchmarks are evidence only on an isolated runner; "
            f"the runner must set {ISOLATED_ENV}=1 (dev machines never produce evidence)"
        )


def profile_for(device: str) -> str:
    _check_device(device)
    return CPU_PROFILE if device == "cpu" else f"{device}-torchscript"


def accelerator_config(base: str, device: str) -> str:
    """Derive an engine config that requests ``device`` and refuses to fall back."""
    _check_device(device)
    if device == "cpu":
        return base
    if not re.search(r'^accelerator_fallback = "cpu"$', base, flags=re.MULTILINE):
        raise ValueError('config has no accelerator_fallback = "cpu" line to replace')
    enable = re.subn(rf"^{device} = false$", f"{device} = true", base, flags=re.MULTILINE)
    if enable[1] != 1:
        raise ValueError(f"config has no [accelerators] {device} = false line")
    return re.sub(
        r'^accelerator_fallback = "cpu"$',
        'accelerator_fallback = "fail"',
        enable[0],
        flags=re.MULTILINE,
    )


def assert_selected(ready_body: Mapping[str, Any], device: str) -> None:
    """Abort unless readiness reports ``device`` as the selected device."""
    _check_device(device)
    accelerator = ready_body.get("accelerator")
    if not isinstance(accelerator, Mapping):
        raise DeviceFallbackError("readiness has no accelerator object; cannot prove the device")
    if accelerator.get("selected") != device:
        reason = accelerator.get("fallback_reason", "unknown")
        raise DeviceFallbackError(
            f"requested {device} but the engine selected {accelerator.get('selected')} "
            f"(reason_code {reason}); refusing to benchmark a fallback"
        )


def parse_vram_used(text: str) -> int:
    try:
        return int(text.strip())
    except ValueError as error:
        raise ValueError(f"unreadable vram value {text!r}") from error


def peak(samples: Sequence[int]) -> int:
    if not samples:
        raise ValueError("no samples")
    return max(samples)


def read_vram_used(root: Path = DRM_ROOT) -> int | None:
    """Largest ``mem_info_vram_used`` across DRM cards, or None when absent."""
    values = []
    for path in sorted(root.glob(VRAM_GLOB)):
        try:
            values.append(parse_vram_used(path.read_text(encoding="utf-8")))
        except OSError, ValueError:
            continue
    return max(values) if values else None


def memory_source(
    device: str, peak_rss_bytes: int, vram_samples: Sequence[int]
) -> dict[str, Any] | None:
    """Device memory peak with the source it came from; never silently skipped."""
    _check_device(device)
    if device == "cpu":
        return None
    if device == "metal":
        return {"source": "process_rss_unified_memory", "peak_bytes": peak_rss_bytes}
    if not vram_samples:
        raise DeviceMemoryUnavailableError(
            "vulkan device memory has no source on this host (needs a DRM card exposing "
            "mem_info_vram_used); a run without it is not evidence"
        )
    return {"source": "drm_mem_info_vram_used", "peak_bytes": peak(vram_samples)}


class VramSampler:
    """Samples DRM VRAM use while the engine runs (Linux Vulkan hosts)."""

    def __init__(self, interval_seconds: float = 0.05, root: Path = DRM_ROOT) -> None:
        self.interval_seconds = interval_seconds
        self.root = root
        self.samples: list[int] = []
        self._stop = threading.Event()
        self._thread = threading.Thread(target=self._run, daemon=True)

    def _run(self) -> None:
        while not self._stop.is_set():
            value = read_vram_used(self.root)
            if value is not None:
                self.samples.append(value)
            self._stop.wait(self.interval_seconds)

    def __enter__(self) -> VramSampler:
        self._thread.start()
        return self

    def __exit__(self, *_args: object) -> None:
        self._stop.set()
        self._thread.join(timeout=2)
