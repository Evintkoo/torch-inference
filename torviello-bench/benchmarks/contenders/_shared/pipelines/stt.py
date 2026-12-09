# Copyright (c) 2026 Torviello.
"""POST /stt (multipart: file, model_id, response_format) on the success path."""

from __future__ import annotations

import numpy as np

from . import audio, multipart, registry
from .runtime import Runtime
from .wire import JSON, PipelineError, envelope

TEXT = "text/plain; charset=utf-8"


def _read_form(body: bytes, content_type: str) -> tuple[bytes | None, str | None, bool]:
    """The (file, model_id, text-response) fields, validated as the engine does."""
    wav: bytes | None = None
    model_id: str | None = None
    as_text = False
    for part in multipart.parse(body, content_type):
        if part.name == "file":
            if wav is not None or not part.data:
                raise PipelineError(400, "exactly one non-empty file is required")
            wav = part.data
        elif part.name == "model_id":
            model_id = part.text().strip()
        elif part.name == "response_format":
            value = part.text().strip()
            if value not in ("json", "text"):
                raise PipelineError(400, "response_format must be json or text")
            as_text = value == "text"
    return wav, model_id, as_text


def handle(body: bytes, content_type: str, runtime: Runtime) -> tuple[int, dict | bytes | str, str]:
    wav, model_id, as_text = _read_form(body, content_type)
    if not model_id or wav is None:
        raise PipelineError(400, "model_id and file are required")
    spec = runtime.spec(model_id)
    if spec.task != registry.TASK_TRANSCRIPTION:
        raise PipelineError(409, "model does not serve transcription")
    source = audio.parse_wav(wav)
    samples = audio.resample(source.samples, source.sample_rate, spec.sample_rate)
    logits = runtime.forward(model_id, samples[None, :])
    labels = runtime.labels(model_id)
    if (
        logits.ndim != 3
        or logits.shape[0] != 1
        or logits.shape[2] != len(labels)
        or not np.isfinite(logits).all()
    ):
        raise PipelineError(500, "unexpected model output")
    text = audio.ctc_greedy(logits[0], labels)
    if as_text:
        return 200, text.encode(), TEXT
    transcript = {
        "text": text,
        "language": spec.language or "und",
        "duration_ms": source.duration_ms(),
    }
    return 200, envelope(transcript, model_id), JSON
