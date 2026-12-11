# Copyright (c) 2026 Torviello.
"""`frozen.json`: values frozen once from the first real run, hash-checked, with ceilings."""

from __future__ import annotations

import hashlib
import json
from collections.abc import Mapping
from pathlib import Path
from typing import Any

T_CELL_MAX = 120

# FR-13 / X8: frozen values and the ceilings the plan wrote before the first run.
T_CELL_MAX_REAL, T_RAW_LAT_CEILING = 600, 0.95
MIN_CELL_REAL_S = 60  # FR-11: a real-model cell lasts at least this long
REAL_WORKLOADS = ("w7", "w8", "w9")


def _check_frozen_values(values: Mapping[str, Any]) -> None:
    if "T_LIMIT" in values:
        raise ValueError("T_LIMIT is the empty set and is never written (FR-5)")
    for cell_key, seconds in values.get("cell_seconds", {}).items():
        real = cell_key.split("/")[0] in REAL_WORKLOADS
        if seconds > (T_CELL_MAX_REAL if real else T_CELL_MAX):
            ceiling = T_CELL_MAX_REAL if real else T_CELL_MAX
            raise ValueError(f"{cell_key}: {seconds} s is above its {ceiling} s ceiling")
        if real and seconds < MIN_CELL_REAL_S:
            raise ValueError(f"{cell_key}: {seconds} s is below its {MIN_CELL_REAL_S} s floor")
    if (raw := values.get("T_RAW_LAT")) is not None:
        if raw > T_RAW_LAT_CEILING:
            raise ValueError(f"T_RAW_LAT {raw} is above its {T_RAW_LAT_CEILING} ceiling")
        if abs(raw - min(0.95, max(0.85, 1 - 0.75 * values["S"]))) > 1e-9:
            raise ValueError("T_RAW_LAT is not min(0.95, max(0.85, 1 - 0.75 S)) of the recorded S")


def _frozen_hash(path: Path) -> Path:
    return path.with_suffix(".sha256")


def write_frozen(path: Path, values: Mapping[str, Any]) -> None:
    """Write `frozen.json` once, with a sha256 beside it; a second write raises (F13)."""
    _check_frozen_values(values)
    text = json.dumps(values, indent=2, sort_keys=True)
    with path.open("x", encoding="utf-8") as handle:
        handle.write(text)
    _frozen_hash(path).write_text(hashlib.sha256(text.encode()).hexdigest(), encoding="utf-8")


def check_frozen(path: Path) -> dict[str, Any]:
    """The frozen values, or ValueError if the file no longer matches its hash or a ceiling."""
    text = path.read_text(encoding="utf-8")
    if hashlib.sha256(text.encode()).hexdigest() != _frozen_hash(path).read_text(encoding="utf-8"):
        raise ValueError("frozen.json hash mismatch: a frozen value was edited")
    values = json.loads(text)
    _check_frozen_values(values)
    return values
