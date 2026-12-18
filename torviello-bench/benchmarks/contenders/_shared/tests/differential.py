# Copyright (c) 2026 Torviello.
"""Compare an engine HTTP response with a pipeline result."""

from __future__ import annotations

import json
import math

VOLATILE_META = {"latency_ms", "request_id"}


def _compare(path: str, engine: object, mine: object, tolerance: float, worst: list[float]) -> None:
    if isinstance(engine, dict):
        assert isinstance(mine, dict) and engine.keys() == mine.keys(), (
            f"{path}: keys {engine.keys()} vs {mine.keys()}"
        )
        for key in engine:
            _compare(f"{path}.{key}", engine[key], mine[key], tolerance, worst)
    elif isinstance(engine, list):
        assert isinstance(mine, list) and len(engine) == len(mine), f"{path}: length"
        for index, (left, right) in enumerate(zip(engine, mine, strict=True)):
            _compare(f"{path}[{index}]", left, right, tolerance, worst)
    elif isinstance(engine, float) or isinstance(mine, float):
        difference = abs(float(engine) - float(mine))
        worst[0] = max(worst[0], difference)
        assert difference <= tolerance, (
            f"{path}: {engine} vs {mine} (diff {difference:.3g} > {tolerance})"
        )
    else:
        assert engine == mine and type(engine) is type(mine), f"{path}: {engine!r} vs {mine!r}"


def assert_json_equal(engine_body: bytes, mine: dict, tolerance: float) -> float:
    """Return the largest absolute float difference; raise on any structural difference."""
    engine = json.loads(engine_body)
    mine = json.loads(json.dumps(mine))
    for document in (engine, mine):
        for key in VOLATILE_META:
            document["meta"].pop(key)
    worst = [0.0]
    _compare("$", engine, mine, tolerance, worst)
    assert math.isfinite(worst[0])
    return worst[0]


def run_json_case(engine, runtime, request, tolerance: float) -> float:
    """POST `request` to the real engine and the pipeline; assert equal; return the worst diff."""
    from pipelines import routes

    status, _, body = engine.post(request.route, request.body, request.content_type)
    mine_status, payload, content_type = routes.dispatch(
        request.route, request.body, request.content_type, runtime
    )
    assert status == 200, f"engine answered {status}: {body[:300]!r}"
    assert mine_status == 200 and content_type == "application/json", payload
    return assert_json_equal(body, payload, tolerance)
