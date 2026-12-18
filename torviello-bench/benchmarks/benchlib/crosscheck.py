# Copyright (c) 2026 Torviello.
"""An independent load generator and the slowed-arm calibration (H11, FR-14, T_XCHECK).

Stdlib `http.client` and `threading` only: this module must share no code with `loadgen` (an `oha`
wrapper), so the two can disagree. The cross-check runs on ResNet-18 only (about 100 rps, within
what Python threads can drive).
"""

from __future__ import annotations

import http.client
import json
import threading
import time
import urllib.parse
from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from benchlib.lane import RunCell

T_XCHECK = 0.03
T_SLOW_GRADED_MIN, T_SLOW_GRADED_TOL = 1.15, 0.03


def independent_rps(url: str, body: bytes, content_type: str, clients: int, seconds: int) -> float:
    """Closed-loop POST rate over `seconds`; only 2xx answers count (a transport error is none)."""
    target = urllib.parse.urlsplit(url)
    deadline = time.monotonic() + seconds
    counts = [0] * clients

    def loop(slot: int) -> None:
        connection = http.client.HTTPConnection(target.hostname or "", target.port, timeout=30)
        while time.monotonic() < deadline:
            try:
                connection.request("POST", target.path, body, {"Content-Type": content_type})
                response = connection.getresponse()
                response.read()
                counts[slot] += response.status // 100 == 2
            except OSError, http.client.HTTPException:
                connection.close()  # reconnect on the next request
                time.sleep(0.05)  # a dead port must not spin a core

    started = time.monotonic()
    threads = [threading.Thread(target=loop, args=(i,)) for i in range(clients)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    return sum(counts) / (time.monotonic() - started)


def agree(
    oha_rps: float,
    other_rps: float,
    limit: float = T_XCHECK,
    log: Callable[[str], None] = print,
) -> bool:
    """True if the two generators' rps differ by at most `limit` (relative to oha's)."""
    if oha_rps <= 0 or other_rps <= 0:
        return False
    rel = abs(other_rps - oha_rps) / oha_rps
    if rel > limit:
        log(json.dumps({"event": "crosscheck_mismatch", "rel_diff": round(rel, 4)}))
    return rel <= limit


@dataclass(frozen=True)
class ArmConfig:
    """A slowed-engine candidate: its environment and its measured cells at ResNet-18 c=2."""

    env: Mapping[str, str]
    measured: Sequence[RunCell]


def graded_target(r_tuned: float) -> float:
    """Graded slowdown: 1.15x, or r_tuned / 1.05 when the tuned ratio is above 1.265."""
    return max(T_SLOW_GRADED_MIN, r_tuned / 1.05)


def calibrate_graded(
    tuned: Sequence[RunCell], grid: Sequence[ArmConfig], r_tuned: float = 0.0
) -> ArmConfig:
    """The grid point whose median-rps slowdown over `tuned` is the target +-0.03, else raise."""
    target = graded_target(r_tuned)
    base = sorted(c.rps for c in tuned)[len(tuned) // 2]
    best = None
    for arm in grid:
        slowdown = base / sorted(c.rps for c in arm.measured)[len(arm.measured) // 2]
        if abs(slowdown - target) <= T_SLOW_GRADED_TOL and (
            best is None or abs(slowdown - target) < best[0]
        ):
            best = (abs(slowdown - target), arm)
    if best is None:
        raise ValueError(f"the instrument cannot be calibrated: no grid point within {target:.3f}")
    return best[1]
