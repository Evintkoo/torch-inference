# Copyright (c) 2026 Torviello.
"""POST /classify (multipart: images, model_id, top_k) on the success path."""

from __future__ import annotations

import numpy as np

from . import imaging, multipart, registry, scoring
from .runtime import Runtime
from .wire import JSON, PipelineError, envelope

MAX_IMAGES = 8  # engine default max_batch_size, clamp(1, 128)
MAX_TOP_K = 1_000
DEFAULT_TOP_K = 5


def _parse_top_k(text: str) -> int:
    try:
        value = int(text.strip())
    except ValueError as error:
        raise PipelineError(400, "top_k is not an integer") from error
    if not 1 <= value <= MAX_TOP_K:
        raise PipelineError(400, "top_k out of range")
    return value


def _read_form(body: bytes, content_type: str) -> tuple[list[bytes], str | None, int]:
    """The (images, model_id, top_k) fields, validated as the engine does."""
    images: list[bytes] = []
    model_id: str | None = None
    top_k = DEFAULT_TOP_K
    for part in multipart.parse(body, content_type):
        if part.name == "images":
            if len(images) >= MAX_IMAGES:
                raise PipelineError(413, "too many images")
            if part.content_type and not part.content_type.startswith("image/"):
                raise PipelineError(415, "part is not an image")
            if not part.data:
                raise PipelineError(400, "empty image")
            images.append(part.data)
        elif part.name == "model_id":
            model_id = part.text().strip()
        elif part.name == "top_k":
            top_k = _parse_top_k(part.text())
    return images, model_id, top_k


def handle(body: bytes, content_type: str, runtime: Runtime) -> tuple[int, dict | bytes, str]:
    images, model_id, top_k = _read_form(body, content_type)
    if not model_id or not images:
        raise PipelineError(400, "model_id and images are required")
    spec = runtime.spec(model_id)
    if spec.task != registry.TASK_CLASSIFICATION or spec.format != "torchscript":
        raise PipelineError(409, "model does not serve classification")
    batch = np.stack([imaging.normalize(imaging.decode(data), spec) for data in images])
    logits = runtime.forward(model_id, batch)
    labels = runtime.labels(model_id)
    if logits.ndim != 2 or logits.shape != (len(images), len(labels)):
        raise PipelineError(500, "unexpected model output shape")
    if not np.isfinite(logits).all():
        raise PipelineError(500, "non-finite model output")
    ranked = scoring.rank(scoring.softmax_rows(logits), labels, top_k)
    return 200, envelope(ranked, model_id), JSON
