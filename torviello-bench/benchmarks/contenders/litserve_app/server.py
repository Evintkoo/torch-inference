# Copyright (c) 2026 Torviello.
"""LitServe serving the shared pipelines (C4).

LitServe's stock endpoint calls `request.json()` (or `request.form()`), so it never hands a
handler the raw body and `Content-Type`. The documented extension point for a different wire
format is a `LitSpec` (`add_endpoint` + the request queue and response buffer it is given), so
`RawSpec` registers the five routes itself, reads `await request.body()` untouched, and sends
`(route, body, content_type)` through LitServe's own queue to the worker. The worker's
`predict` is `pipelines.routes.dispatch`, the same call every rival makes. One LitAPI (one
worker pool) serves all five paths; batching is off (`max_batch_size=1`).

Env: BENCH_THREADS, BENCH_RUNTIME (torch|ort), BENCH_WORKERS, BENCH_PORT, BENCH_API_SERVERS.
"""

import asyncio
import os
import time
import uuid

import litserve as ls
import numpy as np
from fastapi import HTTPException, Request, Response
from fastapi.responses import JSONResponse
from litserve.specs.base import LitSpec
from litserve.utils import LitAPIStatus, ResponseBufferItem
from pipelines import corpus
from pipelines.registry import ALL_MODELS
from pipelines.routes import ROUTES, dispatch
from pipelines.runtime import OrtRuntime, TorchRuntime

WARM_MODELS = (
    os.environ.get("BENCH_MODELS", "").split(",") if os.environ.get("BENCH_MODELS") else ALL_MODELS
)

QUEUE_PATH = "/infer"  # the LitAPI's own path; every route shares its queue and workers


class RawSpec(LitSpec):
    """Pass the raw request body and Content-Type through LitServe's queue, unparsed."""

    def __init__(self) -> None:
        super().__init__()
        self.api_path = QUEUE_PATH

    def __getstate__(self) -> dict:
        state = super().__getstate__()
        state["_endpoints"] = []  # bound methods of self; only the HTTP process needs them
        return state

    def pre_setup(self, lit_api) -> None:
        for path in ROUTES:
            self.add_endpoint(path, self.handle, ["POST"])

    def decode_request(self, request, context_kwargs=None):
        return request

    def encode_response(self, output, context_kwargs=None):
        return output

    async def handle(self, request: Request) -> Response:
        body = await request.body()
        item = (request.url.path, body, request.headers.get("content-type", ""))
        uid, event = str(uuid.uuid4()), asyncio.Event()
        self.response_buffer[uid] = ResponseBufferItem(event)
        self.request_queue.put((self.response_queue_id, uid, time.monotonic(), item))
        await event.wait()
        payload, status = self.response_buffer.pop(uid).response
        if status == LitAPIStatus.ERROR:
            raise HTTPException(status_code=500, detail="Internal server error")
        code, content, content_type = payload
        if isinstance(content, dict):
            return JSONResponse(content, status_code=code)
        return Response(content, status_code=code, media_type=content_type)


class PipelineAPI(ls.LitAPI):
    def setup(self, device) -> None:
        threads = int(os.environ.get("BENCH_THREADS", "1"))
        self.runtime = (
            OrtRuntime(threads)
            if os.environ.get("BENCH_RUNTIME") == "ort"
            else TorchRuntime(threads)
        )
        for model in WARM_MODELS:
            try:
                self.runtime.spec(model)
                if model != "engine-demo-tensor":
                    self.runtime.forward(model, corpus.model_inputs(model)[0].astype(np.float32))
            except Exception:  # noqa: BLE001, S110 (a model with no HTTP route may not warm)
                pass

    def decode_request(self, request, **kwargs):
        return request

    def predict(self, request, **kwargs):
        route, body, content_type = request
        return dispatch(route, body, content_type, self.runtime)

    def encode_response(self, output, **kwargs):
        return output


if __name__ == "__main__":
    api = PipelineAPI(api_path=QUEUE_PATH, spec=RawSpec(), max_batch_size=1)
    server = ls.LitServer(
        api,
        accelerator="cpu",
        devices=1,  # ignored on cpu: the pool size is workers_per_device
        workers_per_device=int(os.environ.get("BENCH_WORKERS", "1")),
        timeout=False,
        fast_queue=os.environ.get("BENCH_FAST_QUEUE", "0") == "1",
        disable_openapi_url=True,
    )
    servers = os.environ.get("BENCH_API_SERVERS")
    server.run(
        host="127.0.0.1",
        port=int(os.environ["BENCH_PORT"]),
        num_api_servers=int(servers) if servers else None,
        log_level="warning",
        generate_client_file=False,
    )
