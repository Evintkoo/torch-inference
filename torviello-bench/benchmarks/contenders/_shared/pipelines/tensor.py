# Copyright (c) 2026 Torviello.
"""POST /infer (JSON `{model_id, input: {dtype, shape, data}}`) on the success path."""

from __future__ import annotations

import json

import numpy as np

from . import registry
from .runtime import Runtime
from .wire import JSON, PipelineError, envelope, f32_list

MAX_RANK = 8
MAX_ELEMENTS = 1_048_576


def handle(body: bytes, content_type: str, runtime: Runtime) -> tuple[int, dict | bytes, str]:
    if not content_type.startswith("application/json"):
        raise PipelineError(415, "expected application/json")
    try:
        request = json.loads(body)
        model_id = request["model_id"]
        tensor = request["input"]
        dtype, shape, data = tensor["dtype"], list(tensor["shape"]), tensor["data"]
    except (ValueError, KeyError, TypeError) as error:
        raise PipelineError(400, "invalid request") from error
    if (
        dtype != "float32"
        or not 1 <= len(shape) <= MAX_RANK
        or any(not isinstance(dim, int) or dim <= 0 for dim in shape)
    ):
        raise PipelineError(400, "invalid tensor")
    elements = int(np.prod(shape, dtype=object))
    if elements > MAX_ELEMENTS:
        raise PipelineError(413, "tensor too large")
    values = np.asarray(data, dtype=np.float32)
    if values.size != elements or not np.isfinite(values).all():
        raise PipelineError(400, "invalid tensor data")
    if runtime.spec(model_id).task != registry.TASK_TENSOR:
        raise PipelineError(409, "model does not serve tensors")
    output = runtime.forward(model_id, values.reshape(shape))
    if not np.isfinite(output).all() or output.size > MAX_ELEMENTS or output.ndim > MAX_RANK:
        raise PipelineError(500, "unexpected model output")
    result = {"dtype": dtype, "shape": list(output.shape), "data": f32_list(output)}
    return 200, envelope(result, model_id), JSON
