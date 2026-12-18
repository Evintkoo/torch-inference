# Copyright (c) 2026 Torviello.
"""WAV parse, linear resample, 16-bit PCM and CTC greedy decode (port of src/audio.rs)."""

from __future__ import annotations

import struct
from dataclasses import dataclass

import numpy as np

from .wire import PipelineError

MAX_AUDIO_SECONDS = 120
MAX_CHANNELS = 8


@dataclass(frozen=True)
class Pcm:
    samples: np.ndarray  # float32 mono
    sample_rate: int

    def duration_ms(self) -> int:
        return len(self.samples) * 1000 // self.sample_rate if self.sample_rate else 0


def _decode(tag: int, bits: int, data: np.ndarray) -> np.ndarray:
    """`data` is `[frames, channels, width]` bytes; return `[frames, channels]` float32."""
    if (tag, bits) == (1, 8):
        return (data[:, :, 0].astype(np.float32) - np.float32(128.0)) / np.float32(128.0)
    if (tag, bits) == (1, 16):
        raw = data.reshape(data.shape[0], data.shape[1], 2).copy().view("<i2")[:, :, 0]
        return raw.astype(np.float32) / np.float32(32768.0)
    if (tag, bits) == (1, 24):
        padded = np.zeros((data.shape[0], data.shape[1], 4), dtype=np.uint8)
        padded[:, :, 1:] = data
        raw = padded.view("<i4")[:, :, 0] >> 8
        return raw.astype(np.float32) / np.float32(8388608.0)
    if (tag, bits) == (1, 32):
        raw = data.copy().view("<i4")[:, :, 0]
        return raw.astype(np.float32) / np.float32(2147483648.0)
    return data.copy().view("<f4")[:, :, 0].astype(np.float32)


def _chunks(data: bytes) -> tuple[tuple[int, int, int, int], bytes]:
    """The fmt fields (tag, channels, rate, bits) and the data chunk body."""
    fmt: tuple[int, int, int, int] | None = None
    body: bytes | None = None
    offset = 12
    while offset + 8 <= len(data):
        chunk_id = data[offset : offset + 4]
        (size,) = struct.unpack_from("<I", data, offset + 4)
        start, end = offset + 8, min(offset + 8 + size, len(data))
        if chunk_id == b"fmt ":
            if end - start < 16:
                raise PipelineError(400, "damaged fmt chunk")
            tag, channels, rate = struct.unpack_from("<HHI", data, start)
            (bits,) = struct.unpack_from("<H", data, start + 14)
            fmt = (tag, channels, rate, bits)
        elif chunk_id == b"data":
            body = data[start:end]
            break
        offset = start + size + (size & 1)
    if fmt is None or body is None:
        raise PipelineError(400, "damaged WAV")
    return fmt, body


def _mono(samples: np.ndarray, channels: int) -> np.ndarray:
    if channels == 1:
        return samples[:, 0]
    # sequential f32 sum then divide, as the engine does
    total = samples[:, 0].copy()
    for channel in range(1, channels):
        total = total + samples[:, channel]
    return total / np.float32(channels)


def parse_wav(data: bytes) -> Pcm:
    if len(data) < 12 or data[:4] != b"RIFF" or data[8:12] != b"WAVE":
        raise PipelineError(415, "not a WAV file")
    (tag, channels, rate, bits), body = _chunks(data)
    if channels == 0 or channels > MAX_CHANNELS or rate == 0:
        raise PipelineError(400, "invalid WAV header")
    width = bits // 8
    frame = width * channels
    if (tag, bits) not in {(1, 8), (1, 16), (1, 24), (1, 32), (3, 32)} or frame == 0:
        raise PipelineError(415, "unsupported WAV sample format")
    frames = len(body) // frame
    if frames == 0:
        raise PipelineError(400, "WAV has no samples")
    if frames > MAX_AUDIO_SECONDS * rate:
        raise PipelineError(413, "audio too long")
    raw = np.frombuffer(body, dtype=np.uint8, count=frames * frame).reshape(frames, channels, width)
    samples = _decode(tag, bits, raw)
    mono = np.ascontiguousarray(_mono(samples, channels), dtype=np.float32)
    if tag == 3 and not np.isfinite(mono).all():
        raise PipelineError(400, "non-finite WAV samples")
    return Pcm(mono, rate)


def resample(samples: np.ndarray, source: int, target: int) -> np.ndarray:
    """Linear interpolation exactly as the engine: f64 positions, f32 blend."""
    if source == target or len(samples) == 0 or source == 0 or target == 0:
        return samples
    ratio = source / target
    length = max(int(np.floor(len(samples) / ratio + 0.5)), 1)
    position = np.arange(length, dtype=np.float64) * ratio
    left = np.minimum(np.floor(position).astype(np.int64), len(samples) - 1)
    right = np.minimum(left + 1, len(samples) - 1)
    fraction = (position - left).astype(np.float32)
    return (samples[left] * (np.float32(1.0) - fraction) + samples[right] * fraction).astype(
        np.float32
    )


def to_pcm16(samples: np.ndarray) -> bytes:
    """Little-endian i16: clamp to [-1, 1], times 32767, round half away from zero; NaN is 0."""
    values = np.asarray(samples, dtype=np.float32)
    clamped = np.where(np.isfinite(values), np.clip(values, -1.0, 1.0), np.float32(0.0)).astype(
        np.float32
    )
    scaled = clamped * np.float32(32767.0)
    magnitude = np.abs(scaled)
    floor = np.floor(magnitude)
    rounded = floor + (magnitude - floor >= 0.5)
    return (np.copysign(rounded, scaled)).astype("<i2").tobytes()


def wav_from_pcm16(pcm: bytes, sample_rate: int) -> bytes:
    length = len(pcm)
    return (
        b"RIFF"
        + struct.pack("<I", 36 + length)
        + b"WAVEfmt "
        + struct.pack("<IHHIIHH", 16, 1, 1, sample_rate, sample_rate * 2, 2, 16)
        + b"data"
        + struct.pack("<I", length)
        + pcm
    )


def ctc_greedy(logits: np.ndarray, labels: list[str]) -> str:
    """Greedy CTC over `[frames, vocab]` logits; blank is `<pad>`, `|` separates words."""
    vocab = len(labels)
    if vocab == 0 or logits.size % vocab:
        return ""
    blank = labels.index("<pad>") if "<pad>" in labels else 0
    best = np.argmax(logits.reshape(-1, vocab), axis=1)  # first maximum, as the strict `>` fold
    text: list[str] = []
    previous: int | None = None
    for index in best.tolist():
        if previous != index and index != blank:
            label = labels[index]
            if label == "|":
                text.append(" ")
            elif not (label.startswith("<") and label.endswith(">")):
                text.append(label)
        previous = index
    return " ".join("".join(text).split())
