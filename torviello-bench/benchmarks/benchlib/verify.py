# Copyright (c) 2026 Torviello.
"""Output parity of a contender against the golden pipeline output (FR3, AC-BENCH-06)."""

from __future__ import annotations

import json
import math
import struct
from dataclasses import dataclass
from typing import Any

T_ABS = 1e-7  # floor so a value near zero is not judged on relative error alone
T_REL = 5e-5  # runtimes differ by <= 3e-6 relative (measured); fp16 rounding is up to ~5e-4
T_PARITY = T_ABS  # kept as the name tests and callers use for the absolute floor
VOLATILE_META = frozenset({"latency_ms", "request_id"})  # per-request timing and ids
PCM_LSB = 1  # a 16-bit PCM sample may differ by one step between runtimes


@dataclass(frozen=True)
class Parity:
    ok: bool
    max_abs_diff: float
    reason: str = ""


def _walk_dict(
    golden: dict, got: Any, path: str, tolerance: float, state: dict, relative: float
) -> None:
    if path.endswith(".meta") and isinstance(got, dict):
        golden = {k: v for k, v in golden.items() if k not in VOLATILE_META}
        got = {k: v for k, v in got.items() if k not in VOLATILE_META}
    if not isinstance(got, dict) or sorted(golden) != sorted(got):
        state["reason"] = f"{path}: keys differ"
        return
    for key in golden:
        _walk(golden[key], got[key], f"{path}.{key}", tolerance, state, relative)


def _walk_list(
    golden: list, got: Any, path: str, tolerance: float, state: dict, relative: float
) -> None:
    if not isinstance(got, list) or len(golden) != len(got):
        state["reason"] = f"{path}: length differs"
        return
    for index, (left, right) in enumerate(zip(golden, got, strict=True)):
        _walk(left, right, f"{path}[{index}]", tolerance, state, relative)


def _walk_float(
    golden: Any, got: Any, path: str, tolerance: float, state: dict, relative: float
) -> None:
    if not isinstance(got, int | float) or isinstance(got, bool) or math.isnan(float(got)):
        state["reason"] = f"{path}: not a number"
        return
    diff = abs(float(golden) - float(got))
    state["max"] = max(state["max"], diff)
    allowed = max(tolerance, relative * abs(float(golden)))
    if diff > allowed:
        state["reason"] = f"{path}: {golden} vs {got} (diff {diff:.3g} > {allowed:.3g})"


def _walk(
    golden: Any, got: Any, path: str, tolerance: float, state: dict[str, Any], relative: float
) -> None:
    if state["reason"]:
        return
    if isinstance(golden, dict):
        _walk_dict(golden, got, path, tolerance, state, relative)
    elif isinstance(golden, list):
        _walk_list(golden, got, path, tolerance, state, relative)
    elif isinstance(golden, float) or isinstance(got, float):
        _walk_float(golden, got, path, tolerance, state, relative)
    elif golden != got:
        state["reason"] = f"{path}: {golden!r} vs {got!r}"


def _pcm(blob: bytes) -> list[int]:
    return list(struct.unpack(f"<{len(blob) // 2}h", blob[: len(blob) // 2 * 2]))


def _wav_samples(blob: bytes) -> tuple[bytes, list[int]]:
    marker = blob.find(b"data")
    if marker < 0:
        return blob, []
    header, data = blob[: marker + 8], blob[marker + 8 :]
    return header, list(struct.unpack(f"<{len(data) // 2}h", data[: len(data) // 2 * 2]))


def compare(
    golden_status: int,
    golden: dict | bytes,
    got_status: int,
    got_body: bytes,
    content_type: str,
    tolerance: float = T_ABS,
    relative: float = T_REL,
) -> Parity:
    """Compare one response with the golden output of the same request."""
    if golden_status != got_status:
        return Parity(False, math.inf, f"status {golden_status} vs {got_status}")
    if isinstance(golden, dict):
        try:
            got = json.loads(got_body)
        except ValueError:
            return Parity(False, math.inf, "response is not JSON")
        state: dict[str, Any] = {"reason": "", "max": 0.0}
        _walk(golden, got, "$", tolerance, state, relative)
        return Parity(not state["reason"], state["max"], state["reason"])
    if content_type.startswith("audio/"):
        if "L16" in content_type:  # raw little-endian 16-bit PCM, no header
            want_head, want, got_head, have = b"", _pcm(golden), b"", _pcm(got_body)
        else:
            want_head, want = _wav_samples(golden)
            got_head, have = _wav_samples(got_body)
        if want_head != got_head or len(want) != len(have):
            return Parity(False, math.inf, "wav header or length differs")
        worst = max((abs(a - b) for a, b in zip(want, have, strict=True)), default=0)
        return Parity(
            worst <= PCM_LSB, float(worst), "" if worst <= PCM_LSB else f"pcm diff {worst}"
        )
    same = golden == got_body
    return Parity(same, 0.0 if same else math.inf, "" if same else "bytes differ")
