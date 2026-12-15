# Copyright (c) 2026 Torviello.
"""Deterministic request bodies for every engine route the process evaluation drives."""

from __future__ import annotations

import io
import json
import math
import struct
import uuid

import numpy as np
from PIL import Image

SEED = 20261215


def image(width: int, height: int, fmt: str = "PNG", seed: int = SEED) -> bytes:
    pixels = np.random.default_rng(seed).integers(0, 256, (height, width, 3), dtype=np.uint8)
    out = io.BytesIO()
    Image.fromarray(pixels).save(out, format=fmt, **({"quality": 90} if fmt == "JPEG" else {}))
    return out.getvalue()


def wav(seconds: float, rate: int = 16000) -> bytes:
    """Mono 16-bit PCM RIFF/WAVE: a 440 Hz tone."""
    count = int(seconds * rate)
    samples = b"".join(
        struct.pack("<h", int(12000 * math.sin(2 * math.pi * 440 * i / rate))) for i in range(count)
    )
    header = b"RIFF" + struct.pack("<I", 36 + len(samples)) + b"WAVEfmt "
    header += struct.pack("<IHHIIHH", 16, 1, 1, rate, rate * 2, 2, 16)
    return header + b"data" + struct.pack("<I", len(samples)) + samples


MEDIA = {"png": "image/png", "jpg": "image/jpeg", "wav": "audio/wav"}


def multipart(fields: list[tuple[str, str | bytes, str | None]]) -> tuple[bytes, str]:
    """`fields` are (name, value, filename-or-None). Returns (body, content type).

    A file part declares a media type from its extension: the engine rejects an image
    part that is not `image/*` with 415.
    """
    boundary = f"bench{uuid.UUID(int=SEED).hex}"
    parts = []
    for name, value, filename in fields:
        disposition = f'form-data; name="{name}"'
        if filename:
            disposition += f'; filename="{filename}"'
        head = f"--{boundary}\r\nContent-Disposition: {disposition}\r\n"
        if filename:
            head += f"Content-Type: {MEDIA.get(filename.rsplit('.', 1)[-1], 'application/octet-stream')}\r\n"
        data = value if isinstance(value, bytes) else value.encode()
        parts.append(head.encode() + b"\r\n" + data + b"\r\n")
    body = b"".join(parts) + f"--{boundary}--\r\n".encode()
    return body, f"multipart/form-data; boundary={boundary}"


def classify(model_id: str, images: list[bytes], top_k: int = 3) -> tuple[bytes, str]:
    fields: list[tuple[str, str | bytes, str | None]] = [("model_id", model_id, None)]
    fields.append(("top_k", str(top_k), None))
    fields += [("images", data, f"img{i}.{_ext(data)}") for i, data in enumerate(images)]
    return multipart(fields)


def _ext(data: bytes) -> str:
    return "jpg" if data[:2] == b"\xff\xd8" else "png"


def detect(model_id: str, data: bytes) -> tuple[bytes, str]:
    return multipart(
        [
            ("model_id", model_id, None),
            ("confidence_threshold", "0.25", None),
            ("iou_threshold", "0.45", None),
            ("max_detections", "100", None),
            ("image", data, "frame.png"),
        ]
    )


def stt(model_id: str, audio: bytes) -> tuple[bytes, str]:
    return multipart([("model_id", model_id, None), ("file", audio, "clip.wav")])


def tts(model_id: str, text: str, fmt: str | None = None) -> tuple[bytes, str]:
    body: dict[str, str] = {"text": text, "model_id": model_id}
    if fmt:
        body["format"] = fmt
    return json.dumps(body).encode(), "application/json"


def tensor(model_id: str, shape: list[int]) -> tuple[bytes, str]:
    count = math.prod(shape)
    data = np.random.default_rng(SEED).standard_normal(count).astype(np.float32).round(4).tolist()
    body = {"model_id": model_id, "input": {"dtype": "float32", "shape": shape, "data": data}}
    return json.dumps(body).encode(), "application/json"


def _varint(value: int) -> bytes:
    out = bytearray()
    while True:
        byte, value = value & 0x7F, value >> 7
        out.append(byte | (0x80 if value else 0))
        if not value:
            return bytes(out)


def _length_delimited(field: int, data: bytes) -> bytes:
    return _varint(field << 3 | 2) + _varint(len(data)) + data


def classify_protobuf(model_id: str, images: list[bytes], top_k: int = 3) -> tuple[bytes, str]:
    """torviello.v1.ClassifyRequest{model_id=1, repeated bytes images=2, optional top_k=3}."""
    body = _length_delimited(1, model_id.encode())
    body += b"".join(_length_delimited(2, data) for data in images)
    body += _varint(3 << 3 | 0) + _varint(top_k)
    return body, "application/x-protobuf"
