# Copyright (c) 2026 Torviello.
"""BentoML 1.4 service serving the shared pipelines (C5).

`@bentoml.service(workers=W)` starts W worker processes; `@bentoml.asgi_app` mounts a raw
Starlette app at "/", so the request body bytes and Content-Type reach `dispatch` untouched
(BentoML's own `@bentoml.api` input parsing would re-decode multipart). Adaptive batching is
off (no `batchable=True` API exists), one inference at a time per process via a lock.
"""

import os
import threading

import bentoml
import numpy as np
from pipelines import corpus
from pipelines.registry import ALL_MODELS
from pipelines.routes import dispatch
from pipelines.runtime import OrtRuntime, TorchRuntime
from starlette.applications import Starlette
from starlette.concurrency import run_in_threadpool
from starlette.requests import Request
from starlette.responses import JSONResponse, Response
from starlette.routing import Route

WARM_MODELS = (
    os.environ.get("BENCH_MODELS", "").split(",") if os.environ.get("BENCH_MODELS") else ALL_MODELS
)

WORKERS = int(os.environ.get("BENCH_WORKERS", "1"))
THREADS = int(os.environ.get("BENCH_THREADS", "1"))
TIMEOUT_S = 300


def _build_runtime():
    return (
        OrtRuntime(THREADS) if os.environ.get("BENCH_RUNTIME") == "ort" else TorchRuntime(THREADS)
    )


def _warm(runtime) -> None:
    for model in WARM_MODELS:
        try:
            runtime.spec(model)
            if model != "engine-demo-tensor":
                runtime.forward(model, corpus.model_inputs(model)[0].astype(np.float32))
        except Exception:  # noqa: BLE001, S110 (a model with no HTTP route may not warm)
            pass


# One runtime per worker process: the module is imported once in each worker.
RUNTIME = _build_runtime()
LOCK = threading.Lock()
_WARMED = threading.Event()


def _run(route: str, body: bytes, content_type: str):
    with LOCK:
        return dispatch(route, body, content_type, RUNTIME)


async def _handle(request: Request) -> Response:
    body = await request.body()
    route = "/" + request.path_params["route"]
    status, payload, content_type = await run_in_threadpool(
        _run, route, body, request.headers.get("content-type", "")
    )
    if isinstance(payload, dict):
        return JSONResponse(payload, status_code=status)
    return Response(payload, status_code=status, media_type=content_type)


async def _live(request: Request) -> Response:
    return JSONResponse(
        {"status": "ok"} if _WARMED.is_set() else {"status": "warming"},
        status_code=200 if _WARMED.is_set() else 503,
    )


# Benchmark fixture, not the product API: one catch-all dispatches every workload
# route to the shared pipelines.
CATCH_ALL = "/{route:path}"
app = Starlette(routes=[Route("/health/live", _live), Route(CATCH_ALL, _handle, methods=["POST"])])


@bentoml.service(workers=WORKERS, traffic={"timeout": TIMEOUT_S})
@bentoml.asgi_app(app, path="/")
class Torviello:
    def __init__(self) -> None:
        _warm(RUNTIME)
        _WARMED.set()
