# Copyright (c) 2026 Torviello.
"""Deterministic request bodies for every workload (seeded; no files, no network)."""

from __future__ import annotations

import io
import json
import struct
from dataclasses import dataclass

import numpy as np
from PIL import Image

from . import registry

BOUNDARY = "----torviello-bench-boundary"
MULTIPART = f"multipart/form-data; boundary={BOUNDARY}"
JSON_TYPE = "application/json"
COUNT = 64
SEED = 20261203


@dataclass(frozen=True)
class Request:
    route: str
    content_type: str
    body: bytes
    model_id: str
    expect_text: bool = False


def multipart_body(fields: list[tuple[str, bytes, str | None]]) -> bytes:
    """`(name, data, content_type)` triples; a content type marks a file part."""
    out = bytearray()
    for name, data, content_type in fields:
        out += f"--{BOUNDARY}\r\n".encode()
        if content_type:
            out += (
                f'Content-Disposition: form-data; name="{name}"; filename="{name}.bin"\r\n'.encode()
            )
            out += f"Content-Type: {content_type}\r\n\r\n".encode()
        else:
            out += f'Content-Disposition: form-data; name="{name}"\r\n\r\n'.encode()
        out += data + b"\r\n"
    out += f"--{BOUNDARY}--\r\n".encode()
    return bytes(out)


def _rng(*salt: int) -> np.random.Generator:
    return np.random.default_rng([SEED, *salt])


def png_image(index: int, size: int, salt: int = 0) -> bytes:
    """A structured RGB image: colour bias, gradient and noise, so classes and scores vary."""
    rng = _rng(1, salt, index)
    bias = rng.uniform(0.1, 0.9, size=3)
    axis = np.linspace(0.0, 1.0, size, dtype=np.float64)
    gradient = np.add.outer(axis * rng.uniform(-0.3, 0.3), axis * rng.uniform(-0.3, 0.3))
    noise = rng.normal(0.0, 0.08, size=(size, size, 3))
    pixels = np.clip((bias[None, None, :] + gradient[:, :, None] + noise) * 255.0, 0, 255).astype(
        np.uint8
    )
    buffer = io.BytesIO()
    Image.fromarray(pixels, "RGB").save(buffer, format="PNG", compress_level=6)
    return buffer.getvalue()


def png_size(blob: bytes) -> tuple[int, int]:
    """(width, height) of the first PNG found in `blob` (a bare file or a multipart body)."""
    at = blob.index(b"\x89PNG\r\n\x1a\n")
    width, height = struct.unpack(">II", blob[at + 16 : at + 24])
    return width, height


def flat_png(value: int, size: int) -> bytes:
    """A single-colour image: equal channel means, so scores tie (index tie-break)."""
    buffer = io.BytesIO()
    Image.new("RGB", (size, size), (value, value, value)).save(buffer, format="PNG")
    return buffer.getvalue()


def _classify_request(model_id: str, images: list[bytes], top_k: int | None) -> Request:
    fields: list[tuple[str, bytes, str | None]] = [("images", data, "image/png") for data in images]
    fields.append(("model_id", model_id.encode(), None))
    if top_k is not None:
        fields.append(("top_k", str(top_k).encode(), None))
    return Request("/classify", MULTIPART, multipart_body(fields), model_id)


def classify_requests(
    model_id: str, n: int = COUNT, top_k: int = 5, size: int | None = None
) -> list[Request]:
    """`n` single-image requests at the model's input size (or `size`, to force the size error)."""
    side = size if size is not None else registry.spec(model_id).height
    return [_classify_request(model_id, [png_image(i, side)], top_k) for i in range(n)]


def classify_variants(model_id: str) -> list[Request]:
    """Batches of 1..8 images: default top_k, top_k above the class count, top_k=1, tied scores."""
    side = registry.spec(model_id).height
    images = [png_image(i, side, salt=7) for i in range(8)]
    return [
        _classify_request(model_id, images[:3], None),
        _classify_request(model_id, images, 3),
        _classify_request(model_id, images[:2], 1),
        _classify_request(model_id, images[:2], 1_000),
        _classify_request(
            model_id, [flat_png(0, side), flat_png(128, side), flat_png(255, side)], 5
        ),
    ]


def _detect_request(index: int, extra: list[tuple[str, bytes, str | None]]) -> Request:
    spec = registry.spec(registry.DEMO_DETECTOR)
    fields = [
        ("image", png_image(index, spec.height, salt=3), "image/png"),
        ("model_id", registry.DEMO_DETECTOR.encode(), None),
        *extra,
    ]
    return Request("/detect", MULTIPART, multipart_body(fields), registry.DEMO_DETECTOR)


def detect_requests(n: int = COUNT) -> list[Request]:
    return [_detect_request(i, []) for i in range(n)]


def detect_variants() -> list[Request]:
    """Thresholds that keep none, some and all of the planted boxes, and a detection cap."""
    cases = [
        ("confidence_threshold", "0.0"),
        ("confidence_threshold", "0.9"),
        ("iou_threshold", "0.0"),
        ("iou_threshold", "1.0"),
        ("max_detections", "1"),
        ("max_detections", "2"),
    ]
    return [
        _detect_request(i, [(name, value.encode(), None)]) for i, (name, value) in enumerate(cases)
    ]


def wav_bytes(samples: np.ndarray, rate: int, bits: int = 16, tag: int = 1) -> bytes:
    """Interleaved `[frames, channels]` floats in [-1, 1] as a canonical WAV."""
    channels = samples.shape[1]
    if (tag, bits) == (3, 32):
        raw = samples.astype("<f4").tobytes()
    elif bits == 8:
        raw = (np.round(samples * 127.0) + 128).astype(np.uint8).tobytes()
    elif bits == 16:
        raw = np.round(samples * 32767.0).astype("<i2").tobytes()
    elif bits == 24:
        ints = np.round(samples * 8388607.0).astype("<i4")
        raw = ints.view(np.uint8).reshape(-1, 4)[:, :3].tobytes()
    else:
        raw = np.round(samples * 2147483647.0).astype("<i4").tobytes()
    frame = channels * bits // 8
    header = struct.pack(
        "<4sI4s4sIHHIIHH4sI",
        b"RIFF",
        36 + len(raw),
        b"WAVE",
        b"fmt ",
        16,
        tag,
        channels,
        rate,
        rate * frame,
        frame,
        bits,
        b"data",
        len(raw),
    )
    return header + raw


def clip(index: int, rate: int = 16_000, seconds: float = 1.0, channels: int = 1) -> np.ndarray:
    rng = _rng(2, index, rate)
    time = np.arange(int(rate * seconds)) / rate
    tone = 0.4 * np.sin(2 * np.pi * rng.uniform(120, 900) * time) + 0.2 * np.sin(
        2 * np.pi * rng.uniform(900, 3000) * time
    )
    mixed = tone + rng.normal(0, 0.02, size=time.shape)
    return np.clip(np.stack([mixed] * channels, axis=1) * (1 + 0.1 * np.arange(channels)), -1, 1)


def _stt_request(
    wav: bytes, extra: list[tuple[str, bytes, str | None]] = (), text: bool = False
) -> Request:
    fields = [("file", wav, "audio/wav"), ("model_id", registry.DEMO_STT.encode(), None), *extra]
    return Request("/stt", MULTIPART, multipart_body(fields), registry.DEMO_STT, expect_text=text)


def stt_requests(n: int = COUNT) -> list[Request]:
    return [_stt_request(wav_bytes(clip(i), 16_000)) for i in range(n)]


def stt_variants() -> list[Request]:
    """Other rates (resample), stereo, 8/24/32-bit and float WAV, and the plain-text response."""
    return [
        _stt_request(wav_bytes(clip(1, 8_000), 8_000)),
        _stt_request(wav_bytes(clip(2, 44_100, 0.5, 2), 44_100)),
        _stt_request(wav_bytes(clip(3), 16_000, 8)),
        _stt_request(wav_bytes(clip(4), 16_000, 24)),
        _stt_request(wav_bytes(clip(5), 16_000, 32)),
        _stt_request(wav_bytes(clip(6), 16_000, 32, tag=3)),
        _stt_request(wav_bytes(clip(7), 16_000), [("response_format", b"text", None)], text=True),
        _stt_request(wav_bytes(clip(8), 16_000), [("response_format", b"json", None)]),
    ]


_WORDS = [
    "hello",
    "world",
    "hold",
    "wheel",
    "load",
    "hello world",
    "Hello, World!",
    "weld ore",
    "old red hold",
    "dowel",
    "route 66",
    "hello   world",
    "héllo wörld",
    "lord",
    "world hello hello",
    "owl",
]


def _tts_request(text: str, extra: dict | None = None) -> Request:
    payload = {"text": text, "model_id": registry.DEMO_TTS, **(extra or {})}
    return Request("/tts", JSON_TYPE, json.dumps(payload).encode(), registry.DEMO_TTS)


def tts_texts(n: int = COUNT) -> list[str]:
    rng = _rng(4)
    return [" ".join(rng.choice(_WORDS, size=int(rng.integers(1, 5)))) for _ in range(n)]


def tts_requests(n: int = COUNT) -> list[Request]:
    return [_tts_request(text) for text in tts_texts(n)]


def tts_variants() -> list[Request]:
    return [
        _tts_request("hello world", {"format": "wav"}),
        _tts_request(
            "hello world", {"format": "pcm_s16le", "voice": "default", "speed": 1.0, "pitch": 1}
        ),
        _tts_request("zzz 123 qq", {"sample_rate": 24_000}),
    ]


def infer_requests(
    model_id: str = registry.DEMO_AFFINE, n: int = COUNT, shape: tuple[int, ...] = (1, 16)
) -> list[Request]:
    out = []
    for i in range(n):
        data = np.round(_rng(5, i).uniform(-2, 2, size=int(np.prod(shape))), 4).astype(np.float32)
        body = {
            "model_id": model_id,
            "input": {"dtype": "float32", "shape": list(shape), "data": data.tolist()},
        }
        out.append(Request("/infer", JSON_TYPE, json.dumps(body).encode(), model_id))
    return out


def infer_variants() -> list[Request]:
    shapes = [(7,), (2, 3, 4), (1, 1, 1, 1), (4, 4)]
    return [r for shape in shapes for r in infer_requests(n=2, shape=shape)]


def model_inputs(model_id: str) -> list[np.ndarray]:
    """Representative forward inputs per model (batch sizes and lengths) for ONNX parity."""
    from . import imaging

    spec = registry.spec(model_id)
    if model_id in (registry.DEMO_CLASSIFIER, registry.BENCH_RESNET):
        images = [
            imaging.normalize(Image.open(io.BytesIO(png_image(i, spec.height, salt=9))), spec)
            for i in range(8)
        ]
        return [np.stack(images[:1]), np.stack(images[:4]), np.stack(images)]
    if model_id == registry.DEMO_DETECTOR:
        return [
            imaging.normalize(Image.open(io.BytesIO(png_image(i, spec.height, salt=3))), spec)[None]
            for i in range(4)
        ]
    if model_id == registry.DEMO_STT:
        return [clip(i)[:, 0].astype(np.float32)[None] for i in range(4)] + [
            clip(9, seconds=0.25)[:, 0].astype(np.float32)[None]
        ]
    if model_id == registry.DEMO_TTS:
        from .tts import tokenize

        return [tokenize(text, list(spec.labels))[None] for text in tts_texts(6)]
    if model_id == registry.TENSOR_MODEL:
        return [_rng(6, i).uniform(-3, 3, size=(1, 4)).astype(np.float32) for i in range(8)] + [
            _rng(6, 99).uniform(-3, 3, size=(5, 4)).astype(np.float32)
        ]
    shapes = [(1, 16), (7,), (2, 3, 4), (1, 1, 1, 1)]
    return [
        _rng(8, i).uniform(-4, 4, size=shape).astype(np.float32) for i, shape in enumerate(shapes)
    ]
