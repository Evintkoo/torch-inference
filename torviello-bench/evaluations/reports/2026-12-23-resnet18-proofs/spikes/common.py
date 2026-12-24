# Copyright (c) 2026 Torviello.
"""Shared by the 0087 spikes: paths, host gate (load1 <= 20, CPU busy <= 60 %), records."""

import json
import os
import re
import subprocess
import sys
import time
from datetime import datetime
from pathlib import Path

SPIKES = Path(__file__).resolve().parent
REPO = SPIKES.parents[4]
BENCH = REPO / "torviello-bench" / "benchmarks"
# Model files and venvs are git-ignored, so they only exist in the main checkout (read only).
MAIN = REPO.parents[2]
MAIN_BENCH = MAIN / "torviello-bench" / "benchmarks"
sys.dont_write_bytecode = True
sys.path[:0] = [str(BENCH), str(BENCH / "contenders" / "_shared")]

from benchlib import hostgate  # noqa: E402
from pipelines import registry  # noqa: E402


def emit(*parts):
    sys.stdout.write(" ".join(map(str, parts)) + "\n")
    sys.stdout.flush()


registry.fixtures_dir = lambda: MAIN_BENCH / "fixtures" / "models"
LIMITS = hostgate.HostLimits(max_load1=20.0, max_cpu_busy_pct=60.0, allow_battery=True)  # owner decision 2026-12-23
MIN_BATTERY_PCT = 25
LAST = {}  # power facts of the latest gate, added to every appended row
GIVE_UP_S = float(os.environ.get("SPIKE_GIVE_UP_S", 45 * 60))


def log(*parts):
    emit(datetime.now().strftime("%H:%M:%S"), *parts)


class GateTimeout(RuntimeError):
    pass


_waited = 0.0


def battery():
    """(percent, source, low power mode); the owner's stop conditions for battery runs."""
    batt = subprocess.run(["/usr/bin/pmset", "-g", "batt"], capture_output=True, text=True).stdout
    mode = subprocess.run(["/usr/bin/pmset", "-g"], capture_output=True, text=True).stdout
    pct = int(re.search(r"(\d+)%", batt).group(1))
    low = bool(re.search(r"(lowpowermode|powermode)\s+1", mode))
    return pct, "ac" if "AC Power" in batt else "battery", low


def gate():
    """Wait for the host gate; the give-up budget is the total refused time of this process."""
    global _waited
    while True:
        pct, source, low = battery()
        if low or (source == "battery" and pct < MIN_BATTERY_PCT):
            raise GateTimeout(f"stop: battery {pct}% low_power_mode={low}")
        try:
            host = hostgate.check(LIMITS)
        except hostgate.HostBusy as busy:
            if _waited >= GIVE_UP_S:
                raise GateTimeout(str(busy)) from None
            log("refused:", busy, f"(waited {_waited:.0f}s)")
            time.sleep(30)
            _waited += 33
            continue
        note = "on battery, owner approved" if source == "battery" else "on ac"
        LAST.update(battery_pct=pct, power_note=note)
        return host


def append(name, row):
    with (SPIKES / name).open("a") as handle:
        handle.write(json.dumps(row | LAST) + "\n")
