# Copyright (c) 2026 Torviello.
"""Host facts for the evidence record: macOS sysctl, or the cgroup caps inside the container."""

from __future__ import annotations

import os
import platform
import subprocess  # noqa: S404
from typing import Any

from benchlib import container


def run_out(*command: str) -> str:
    done = subprocess.run(command, capture_output=True, text=True, check=False)  # noqa: S603
    return done.stdout.strip()


def _sysctl(key: str) -> str:
    return run_out("/usr/sbin/sysctl", "-n", key)


def host_manifest() -> dict[str, Any]:
    if os.environ.get("BENCH_LANE") == "container":
        caps = container.read_caps()
        return {
            "chip": f"{container.LANE_LABEL} on {platform.machine()}",
            "cores": int(caps.cpus),
            "os": platform.platform(),
            "ram_gb": round(caps.memory_bytes / 2**30),
        }
    return {
        "chip": _sysctl("machdep.cpu.brand_string"),
        "cores": int(_sysctl("hw.ncpu") or 0),
        "os": f"macOS {platform.mac_ver()[0]}",
        "ram_gb": round(int(_sysctl("hw.memsize") or 0) / 2**30),
    }
