# Copyright (c) 2026 Torviello.
"""Refuse to benchmark on a busy, throttled or battery-powered host (FR5, AC-BENCH-08)."""

from __future__ import annotations

import os
import re
import shutil
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Any

TOP = shutil.which("top") or "/usr/bin/top"
PMSET = shutil.which("pmset") or "/usr/bin/pmset"


class HostBusy(RuntimeError):
    """The host failed a quiet-host check; the message names every failed check."""


@dataclass(frozen=True)
class HostLimits:
    max_load1: float = 5.0  # headroom check, not silence: the budget is capped by the harness
    max_cpu_busy_pct: float = 40.0
    sample_seconds: int = 3
    allow_battery: bool = False  # owner override 2026-12-03: run unplugged; the result then says so

    @classmethod
    def from_env(cls) -> HostLimits:
        return cls(allow_battery=os.environ.get("BENCH_ALLOW_BATTERY") == "1")


def parse_cpu_busy(text: str) -> float:
    """Percent of CPU not idle, from the last `CPU usage:` line of `top -l N`."""
    lines = re.findall(r"CPU usage:.*?([\d.]+)% idle", text)
    if not lines:
        raise ValueError("no CPU usage line in top output")
    return round(100.0 - float(lines[-1]), 2)


def parse_power(text: str) -> str:
    return "ac" if "AC Power" in text else "battery"


def parse_thermal(text: str) -> str:
    limit = re.search(r"CPU_Scheduler_Limit\s*=\s*(\d+)", text)
    if limit and int(limit.group(1)) < 100:
        return "throttled"
    return "nominal" if "No thermal warning level" in text or not limit else "throttled"


def _run(*args: str) -> str:
    return subprocess.run(args, check=False, capture_output=True, text=True).stdout  # noqa: S603


def parse_proc_stat(first: str, second: str) -> float:
    """Percent of CPU not idle between two `/proc/stat` first lines (Linux lane)."""

    def totals(line: str) -> tuple[int, int]:
        fields = [int(value) for value in line.split()[1:]]
        return sum(fields), fields[3] + fields[4]  # idle + iowait

    total_a, idle_a = totals(first)
    total_b, idle_b = totals(second)
    span = max(1, total_b - total_a)
    return round(100.0 * (1 - (idle_b - idle_a) / span), 2)


def _read_linux(sample_seconds: int) -> dict[str, Any]:
    import time

    def line() -> str:
        return Path("/proc/stat").read_text(encoding="utf-8").splitlines()[0]

    first = line()
    time.sleep(max(1, sample_seconds))
    return {
        "load1": round(os.getloadavg()[0], 2),
        "cpu_busy_pct": parse_proc_stat(first, line()),
        "power": "container",
        "thermal": "nominal",
        "cores": os.cpu_count(),
    }


def read_host(sample_seconds: int = 3) -> dict[str, Any]:
    # Only macOS has `top -l` and `pmset`; any other host (a container, a
    # Linux CI runner) is read from /proc/stat.
    if os.environ.get("BENCH_LANE") == "container" or sys.platform != "darwin":
        return _read_linux(sample_seconds)
    samples = max(2, sample_seconds)
    return {
        "load1": round(os.getloadavg()[0], 2),
        "cpu_busy_pct": parse_cpu_busy(_run(TOP, "-l", str(samples), "-s", "1", "-n", "0")),
        "power": parse_power(_run(PMSET, "-g", "batt")),
        "thermal": parse_thermal(_run(PMSET, "-g", "therm")),
        "cores": os.cpu_count(),
    }


def check(limits: HostLimits, record: dict[str, Any] | None = None) -> dict[str, Any]:
    host = record if record is not None else read_host(limits.sample_seconds)
    failures = []
    if host["load1"] > limits.max_load1:
        failures.append(f"load1 {host['load1']} > {limits.max_load1}")
    if host["cpu_busy_pct"] > limits.max_cpu_busy_pct:
        failures.append(f"cpu_busy {host['cpu_busy_pct']}% > {limits.max_cpu_busy_pct}%")
    battery_ok = limits.allow_battery and host["power"] == "battery"
    if host["power"] not in ("ac", "container") and not battery_ok:
        failures.append(f"power {host['power']} (need ac)")
    if host["thermal"] != "nominal":
        failures.append(f"thermal {host['thermal']}")
    if failures:
        raise HostBusy("; ".join(failures))
    return host
