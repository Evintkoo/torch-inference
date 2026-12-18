# Copyright (c) 2026 Torviello.
"""POST /tts (JSON: text, model_id, format) on the success path (ports api/tts and tts/text.rs)."""

from __future__ import annotations

import json

import numpy as np

from . import audio, registry
from .runtime import Runtime
from .wire import PipelineError

OUTPUT_RATE = 24_000
MAX_TEXT_CHARS = 5_000
MAX_OUTPUT_SECONDS = 60
MAX_TOKENS = 400
PCM_TYPE = "audio/L16; rate=24000; channels=1"
WAV_TYPE = "audio/wav"
WORD_START, UNKNOWN, END = "▁", "<unk>", "</s>"


def tokenize(text: str, labels: list[str]) -> np.ndarray:
    """Character-level SentencePiece-style ids as float32 (`▁` before each word, `</s>` last)."""
    index = {label: position for position, label in enumerate(labels)}
    missing = [piece for piece in (WORD_START, UNKNOWN, END) if piece not in index]
    if missing:
        raise PipelineError(503, "vocabulary lacks special pieces")
    ids: list[int] = []
    for word in text.split():
        ids.append(index[WORD_START])
        in_unknown_run = False
        for character in word:
            if character in index:
                ids.append(index[character])
                in_unknown_run = False
            elif not in_unknown_run:
                ids.append(index[UNKNOWN])
                in_unknown_run = True
        if len(ids) >= MAX_TOKENS:
            raise PipelineError(413, "text too long")
    if not ids:
        raise PipelineError(400, "text is empty")
    ids.append(index[END])
    if len(ids) > MAX_TOKENS:
        raise PipelineError(413, "text too long")
    return np.asarray(ids, dtype=np.float32)


def _parse(body: bytes, content_type: str) -> tuple[dict, str]:
    if not content_type.startswith("application/json"):
        raise PipelineError(415, "expected application/json")
    try:
        request = json.loads(body)
        text, model_id = request["text"], request["model_id"]
    except (ValueError, KeyError, TypeError) as error:
        raise PipelineError(400, "invalid request") from error
    if not isinstance(text, str) or not isinstance(model_id, str) or not text.strip():
        raise PipelineError(400, "invalid request")
    if len(text) > MAX_TEXT_CHARS:
        raise PipelineError(413, "text too long")
    unit = lambda value: value is None or abs(float(value) - 1.0) < 2.220446049250313e-16  # noqa: E731
    if (
        not unit(request.get("speed"))
        or not unit(request.get("pitch"))
        or request.get("voice") not in (None, "default")
        or request.get("sample_rate") not in (None, OUTPUT_RATE)
    ):
        raise PipelineError(400, "unsupported option")
    output = request.get("format")
    if output not in (None, "pcm_s16le", "wav"):
        raise PipelineError(400, "unsupported format")
    return request, "wav" if output == "wav" else "pcm"


def handle(body: bytes, content_type: str, runtime: Runtime) -> tuple[int, dict | bytes, str]:
    request, output = _parse(body, content_type)
    model_id = request["model_id"]
    spec = runtime.spec(model_id)
    if spec.task != registry.TASK_SYNTHESIS:
        raise PipelineError(409, "model does not serve synthesis")
    ids = tokenize(request["text"], runtime.labels(model_id))
    waveform = runtime.forward(model_id, ids[None, :])
    if (
        waveform.ndim != 2
        or waveform.shape[0] != 1
        or waveform.size == 0
        or waveform.size > MAX_OUTPUT_SECONDS * spec.sample_rate
        or not np.isfinite(waveform).all()
    ):
        raise PipelineError(500, "unexpected model output")
    pcm = audio.to_pcm16(audio.resample(waveform[0], spec.sample_rate, OUTPUT_RATE))
    if output == "wav":
        return 200, audio.wav_from_pcm16(pcm, OUTPUT_RATE), WAV_TYPE
    return 200, pcm, PCM_TYPE
