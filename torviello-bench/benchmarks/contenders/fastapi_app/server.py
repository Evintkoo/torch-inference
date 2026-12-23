# Copyright (c) 2026 Torviello.
"""FastAPI + uvicorn serving the shared pipelines (C1 with torch, C3 with ONNX Runtime).

One inference at a time per process (a lock), `--workers` processes: the compute budget
is workers x threads, the same split the engine uses (permits x intra-op threads).
"""

import os
import threading

from fastapi import FastAPI, Request, Response
from fastapi.concurrency import run_in_threadpool
from fastapi.responses import JSONResponse
from pipelines.registry import ALL_MODELS
from pipelines.routes import dispatch
from pipelines.runtime import OrtRuntime, TorchRuntime

WARM_MODELS = (
    os.environ.get("BENCH_MODELS", "").split(",") if os.environ.get("BENCH_MODELS") else ALL_MODELS
)

THREADS = int(os.environ.get("BENCH_THREADS", "1"))
KIND = os.environ.get("BENCH_RUNTIME", "torch")
RUNTIME = OrtRuntime(THREADS, KIND == "ort-coreml") if KIND.startswith("ort") else TorchRuntime(THREADS)
LOCK = threading.Lock()
app = FastAPI(docs_url=None, redoc_url=None, openapi_url=None)


@app.on_event("startup")
def warm() -> None:
    for model in WARM_MODELS:
        try:
            RUNTIME.spec(model)
            if model != "engine-demo-tensor":
                RUNTIME.forward(model, _zeros(model))
        except Exception:  # noqa: BLE001, S110 (a model with no HTTP route may not warm)
            pass


def _zeros(model: str):
    import numpy as np
    from pipelines import corpus

    return corpus.model_inputs(model)[0].astype(np.float32)


@app.get("/health/live")
def live() -> dict[str, str]:
    return {"status": "ok"}


def _run(route: str, body: bytes, content_type: str):
    with LOCK:
        return dispatch(route, body, content_type, RUNTIME)


# Benchmark fixture, not the product API: one catch-all dispatches every workload
# route to the shared pipelines.
CATCH_ALL = "/{route:path}"


@app.post(CATCH_ALL)
async def handle(route: str, request: Request) -> Response:
    body = await request.body()
    status, payload, content_type = await run_in_threadpool(
        _run, "/" + route, body, request.headers.get("content-type", "")
    )
    if isinstance(payload, dict):
        return JSONResponse(payload, status_code=status)
    return Response(payload, status_code=status, media_type=content_type)
