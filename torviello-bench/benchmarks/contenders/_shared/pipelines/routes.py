# Copyright (c) 2026 Torviello.
"""Route table: `dispatch(route, body, content_type, runtime)` -> (status, payload, type)."""

from __future__ import annotations

from collections.abc import Callable

from . import classify, detect, stt, tensor, tts
from .runtime import Runtime
from .wire import JSON, PipelineError

Handler = Callable[[bytes, str, Runtime], tuple[int, "dict | bytes", str]]
ROUTES: dict[str, Handler] = {
    "/classify": classify.handle,
    "/detect": detect.handle,
    "/stt": stt.handle,
    "/tts": tts.handle,
    "/infer": tensor.handle,
}


def dispatch(
    route: str, body: bytes, content_type: str, runtime: Runtime
) -> tuple[int, dict | bytes, str]:
    """Run one request; a refused request becomes `(status, {"error": {...}}, json)`."""
    handler = ROUTES.get(route)
    if handler is None:
        return 404, {"error": {"message": f"unknown route {route}"}}, JSON
    try:
        return handler(body, content_type, runtime)
    except PipelineError as error:
        return error.status, {"error": {"message": error.message}}, JSON
