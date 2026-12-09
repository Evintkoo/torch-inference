# Copyright (c) 2026 Torviello.
"""TorchServe custom handler: feeds the shared pipelines the request the client sent.

The model name is the route (`classify`, `detect`, `stt`, `tts`, `infer`). The runtime is built
once per worker in `initialize` and each request is `pipelines.routes.dispatch(...)`, the same
function every other contender calls.

What TorchServe changes before the handler sees a request, and how this undoes it:

* JSON bodies are decoded by the worker unless `TS_DECODE_INPUT_REQUEST=false` (set by the
  adapter), so the handler receives the original body bytes.
* A multipart body is split by the Java front end into one entry per field and the original
  bytes are gone. `Service.retrieve_data_for_inference` also stores the entries in a dict keyed
  by field name, which drops repeated fields (`images` may repeat). The patch below keeps every
  entry in order under one extra key, and `_rebuild_multipart` writes them back out with the
  original boundary. Field values are byte-identical; the framing is rebuilt, and a part whose
  type is the front end's default `text/plain` is written without a Content-Type line.
"""

import itertools
import json
import os

import numpy as np
from benchlib import workloads
from pipelines import corpus, registry, wire
from pipelines.routes import dispatch
from pipelines.runtime import TorchRuntime
from ts.service import Service

PARTS_KEY = "\0parts"
ROUTE_MODELS = {
    "classify": (registry.DEMO_CLASSIFIER, registry.BENCH_RESNET),
    "infer": (registry.DEMO_AFFINE,),
    "detect": (registry.DEMO_DETECTOR,),
    "stt": (registry.DEMO_STT,),
    "tts": (registry.DEMO_TTS,),
}
_original = Service.retrieve_data_for_inference


def _keep_every_field(batch):
    headers, inputs, ids = _original(batch)
    for entry, request in zip(inputs, batch, strict=True):
        entry[PARTS_KEY] = [
            (item["name"], item["contentType"], item["value"]) for item in request["parameters"]
        ]
    return headers, inputs, ids


Service.retrieve_data_for_inference = staticmethod(_keep_every_field)


def _header(context, name: str) -> str:
    for key, value in context.get_all_request_header(0).items():
        if isinstance(value, str) and key.lower() == name:
            return value
    return ""


def _as_bytes(value) -> bytes:
    if isinstance(value, bytes | bytearray):
        return bytes(value)
    if isinstance(value, str):
        return value.encode("utf-8")
    return json.dumps(value, separators=(",", ":")).encode("utf-8")


def _boundary(content_type: str) -> str:
    for piece in content_type.split(";")[1:]:
        key, _, value = piece.strip().partition("=")
        if key.lower() == "boundary":
            return value.strip().strip('"')
    return ""


def _rebuild_multipart(parts, content_type: str) -> bytes:
    boundary = _boundary(content_type).encode()
    out = bytearray()
    for name, part_type, value in parts:
        out += (
            b"--" + boundary + b'\r\nContent-Disposition: form-data; name="' + name.encode() + b'"'
        )
        if part_type and not part_type.lower().startswith("text/plain"):
            out += b"\r\nContent-Type: " + part_type.encode()
        out += b"\r\n\r\n" + _as_bytes(value) + b"\r\n"
    return bytes(out + b"--" + boundary + b"--\r\n")


def _body(request: dict, content_type: str) -> bytes:
    if content_type.lower().startswith("multipart/form-data"):
        return _rebuild_multipart(request[PARTS_KEY], content_type)
    (_, _, value), *_rest = request[PARTS_KEY]
    return _as_bytes(value)


class BenchHandler:
    def __init__(self) -> None:
        self.runtime: TorchRuntime | None = None
        self.route = ""

    def initialize(self, context) -> None:
        self.route = "/" + context.model_name
        self.runtime = TorchRuntime(int(os.environ.get("BENCH_THREADS", "1")))
        for model in ROUTE_MODELS[context.model_name]:
            self.runtime.spec(model)
            self.runtime.forward(model, corpus.model_inputs(model)[0].astype(np.float32))
        for (
            workload
        ) in workloads.WORKLOADS:  # one full request per workload: decode, forward, encode
            if workload.route == self.route:
                request = workloads.request_for(workload, 0)
                dispatch(self.route, request.body, request.content_type, self.runtime)
        wire._request_ids = itertools.count(1)  # warm-up must not consume response request ids

    def handle(self, data, context):
        content_type = _header(context, "content-type")
        out = []
        for index, request in enumerate(data):
            kind = content_type
            if not kind:
                kind = request[PARTS_KEY][0][1] if request[PARTS_KEY] else ""
            status, payload, answer_type = dispatch(
                self.route, _body(request, kind), kind, self.runtime
            )
            if isinstance(payload, dict):
                payload = json.dumps(
                    payload, ensure_ascii=False, allow_nan=False, separators=(",", ":")
                ).encode()
            context.set_response_status(status, idx=index)
            context.set_response_content_type(index, answer_type)
            out.append(payload)
        return out
