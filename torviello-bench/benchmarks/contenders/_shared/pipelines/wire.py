# Copyright (c) 2026 Torviello.
"""Response envelope, error type and f32 JSON rendering shared by every route.

The engine serializes `f32` with the shortest decimal that round-trips (serde_json).
`f32_json` produces the Python float that prints as that same decimal, so a response
body is the same text the engine would send, not a longer double expansion.
"""

from __future__ import annotations

import itertools

import numpy as np

ENGINE_VERSION = "1.0.0"  # CARGO_PKG_VERSION of torviello-engine
JSON = "application/json"
_request_ids = itertools.count(1)


class PipelineError(Exception):
    """A request the engine would refuse (or that this port cannot match exactly)."""

    def __init__(self, status: int, message: str) -> None:
        super().__init__(message)
        self.status = status
        self.message = message


def f32_json(value: float | np.floating) -> float:
    """Python float whose repr equals the shortest f32 decimal of `value`."""
    return float(str(np.float32(value)))


def f32_list(values: np.ndarray) -> list[float]:
    return [float(str(v)) for v in np.asarray(values, dtype=np.float32).ravel()]


def envelope(data: object, model_id: str, backend: str = "cpu") -> dict[str, object]:
    return {
        "data": data,
        "meta": {
            "latency_ms": 0,
            "model_id": model_id,
            "backend": backend,
            "postprocessing_applied": False,
            "postprocess_steps": [],
            "warnings": [],
            "version": ENGINE_VERSION,
            "request_id": f"bench-{next(_request_ids)}",
        },
    }
