# Copyright (c) 2026 Torviello.
"""Image decode and `[0, 1]` channel-first normalization (port of api/classify/preprocess.rs).

Only the same-size path is ported: the benchmark inputs are already model-sized, where the
engine's Triangle resize is the identity. Any other size is a clear error rather than a
different filter. PNG decode is lossless, so pixels equal the Rust `image` crate's.
"""

from __future__ import annotations

import io

import numpy as np
from PIL import Image, UnidentifiedImageError

from .registry import ModelSpec
from .wire import PipelineError

MAX_DECODE_DIMENSION = 8192
_MODES = {1: "L", 3: "RGB", 4: "RGBA"}
_MAX_VALUE = np.float32(255.0)


def decode(data: bytes) -> Image.Image:
    try:
        image = Image.open(io.BytesIO(data))
        if image.width > MAX_DECODE_DIMENSION or image.height > MAX_DECODE_DIMENSION:
            raise PipelineError(400, "image too large")
        image.load()
    except (UnidentifiedImageError, OSError, SyntaxError) as error:
        raise PipelineError(400, "invalid image") from error
    return image


def normalize(image: Image.Image, spec: ModelSpec) -> np.ndarray:
    """float32 `[channels, height, width]`, values `u8 / 255`."""
    mode = _MODES.get(spec.channels)
    if mode is None:
        raise PipelineError(503, "backend unavailable: unsupported channel count")
    if image.size != (spec.width, spec.height):
        raise PipelineError(
            422,
            f"image is {image.width}x{image.height}, model input is {spec.width}x{spec.height}: "
            "resize is not ported (benchmark inputs must be model-sized)",
        )
    pixels = np.asarray(image if image.mode == mode else image.convert(mode), dtype=np.uint8)
    if pixels.ndim == 2:
        pixels = pixels[:, :, None]
    return np.ascontiguousarray(pixels.transpose(2, 0, 1)).astype(np.float32) / _MAX_VALUE
