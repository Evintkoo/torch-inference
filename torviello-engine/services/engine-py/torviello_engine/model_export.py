# Copyright (c) 2026 Torviello.
"""Export TorchScript model assets in the layout the engine installs.

Run with a Python that has ``torch`` (and ``torchvision`` for ``classifier``):

    python3 -m torviello_engine.model_export detector-fixture --out models/engine-demo-detector
    python3 -m torviello_engine.model_export classifier --out /path/to/models/mobilenet-v3-small

The output directory receives ``asset.bin`` and ``manifest.json`` (the engine's
asset store layout) and the command prints the ``[[models]]`` registry entry
whose ``content_hash`` matches the exported bytes. ``torch`` is imported only
inside the exporters, so importing this module needs no machine-learning
dependency.
"""

from __future__ import annotations

import argparse
import contextlib
import hashlib
import json
import sys
import time
from pathlib import Path

DETECTOR_ID = "engine-demo-detector"
DETECTOR_LABELS = ["square", "marker"]
DETECTOR_SIZE = 64
# Rows are [cx, cy, w, h, objectness, class scores...] in input pixels.
# Row 0 and row 1 overlap heavily on the same class: non-maximum suppression
# must keep only row 0. Row 3 stays below the default 0.25 confidence.
DETECTOR_ROWS = [
    [32.0, 32.0, 20.0, 20.0, 0.9, 0.9, 0.1],
    [34.0, 34.0, 20.0, 20.0, 0.8, 0.9, 0.1],
    [48.0, 16.0, 10.0, 10.0, 0.9, 0.2, 0.8],
    [10.0, 50.0, 8.0, 8.0, 0.2, 0.9, 0.1],
]


def sha256_digest(data: bytes) -> str:
    """Return the engine's ``sha256:<hex>`` digest string for ``data``."""
    return "sha256:" + hashlib.sha256(data).hexdigest()


def manifest_for(model_id: str, data: bytes, activated_at: int | None = None) -> dict[str, object]:
    """Build the asset manifest the engine's store validates."""
    return {
        "model_id": model_id,
        "digest": sha256_digest(data),
        "size_bytes": len(data),
        "activated_at": int(time.time()) if activated_at is None else activated_at,
    }


def registry_entry(  # noqa: PLR0913
    *,
    model_id: str,
    display_name: str,
    task: str,
    data: bytes,
    license_id: str,
    description: str,
    labels: list[str],
    size: int,
    version: str = "1.0.0",
) -> str:
    """Render the registry TOML entry for an exported asset."""
    quoted = ", ".join(json.dumps(label) for label in labels)
    return "\n".join(
        [
            "[[models]]",
            f"id = {json.dumps(model_id)}",
            f"display_name = {json.dumps(display_name)}",
            f"version = {json.dumps(version)}",
            f"task = {json.dumps(task)}",
            'format = "torchscript"',
            f"size_bytes = {len(data)}",
            f"content_hash = {json.dumps(sha256_digest(data))}",
            f"source_url = {json.dumps(f'https://models.torviello.local/{model_id}-{version}.pt')}",
            f"license = {json.dumps(license_id)}",
            f"description = {json.dumps(description)}",
            'backend_requirements = ["cpu"]',
            "input_channels = 3",
            f"input_height = {size}",
            f"input_width = {size}",
            f"labels = [{quoted}]",
            "",
        ]
    )


def write_asset(out: Path, model_id: str, data: bytes) -> None:
    """Write ``asset.bin`` and ``manifest.json`` into ``out``."""
    out.mkdir(parents=True, exist_ok=True)
    (out / "asset.bin").write_bytes(data)
    (out / "manifest.json").write_text(
        json.dumps(manifest_for(model_id, data), separators=(",", ":")) + "\n",
        encoding="utf-8",
    )


def _trace_bytes(module: object, example: object) -> bytes:
    import io

    import torch

    traced = torch.jit.trace(module, example)  # type: ignore[arg-type]
    buffer = io.BytesIO()
    torch.jit.save(traced, buffer)
    return buffer.getvalue()


def export_detector_fixture(out: Path) -> str:
    """Trace the planted-box detector used by the ``/detect`` tests."""
    import torch

    class Planted(torch.nn.Module):
        def __init__(self) -> None:
            super().__init__()
            self.register_buffer("rows", torch.tensor([DETECTOR_ROWS]))

        def forward(self, x: torch.Tensor) -> torch.Tensor:
            return self.rows + x.sum() * 0.0

    data = _trace_bytes(Planted(), torch.zeros(1, 3, DETECTOR_SIZE, DETECTOR_SIZE))
    write_asset(out, DETECTOR_ID, data)
    return registry_entry(
        model_id=DETECTOR_ID,
        display_name="Engine demo detector",
        task="detection",
        data=data,
        license_id="MIT",
        description="Planted-box TorchScript detector fixture; output is [1, 4, 7] rows of "
        "cx, cy, w, h, objectness, two class scores. Not a trained model.",
        labels=DETECTOR_LABELS,
        size=DETECTOR_SIZE,
    )


TENSOR_FIXTURE_ID = "engine-demo-affine"


def export_tensor_fixture(out: Path) -> str:
    """Trace y = 2x + 1 so tests can assert exact values for any shape."""
    import torch

    class Affine(torch.nn.Module):
        def forward(self, x: torch.Tensor) -> torch.Tensor:
            return x * 2.0 + 1.0

    data = _trace_bytes(Affine(), torch.zeros(2, 3))
    write_asset(out, TENSOR_FIXTURE_ID, data)
    return registry_entry(
        model_id=TENSOR_FIXTURE_ID,
        display_name="Engine demo affine tensor",
        task="tensor",
        data=data,
        license_id="MIT",
        description="Elementwise y = 2x + 1 for any float32 shape; a fixture, not a trained model.",
        labels=[],
        size=1,
    )


STT_FIXTURE_ID = "engine-demo-stt"
STT_FIXTURE_LABELS = ["<pad>", "<s>", "</s>", "<unk>", "|", "h", "i", "y", "o"]
# Frame argmax ids that CTC-collapse to "hi yo" (a blank, '|' and specials included).
STT_FIXTURE_FRAMES = [5, 5, 0, 6, 0, 4, 7, 8, 3, 1]


def _speech_registry_entry(**fields: object) -> str:
    entry = registry_entry(**fields)  # type: ignore[arg-type]
    return entry.replace("input_channels = 3\n", "").replace(
        'backend_requirements = ["cpu"]\n',
        'backend_requirements = ["cpu"]\nsample_rate = 16000\nlanguage = "en"\n',
    )


def export_stt_fixture(out: Path) -> str:
    """Trace a CTC fixture that emits planted frames for any waveform."""
    import torch

    vocab = len(STT_FIXTURE_LABELS)
    planted = torch.zeros(1, len(STT_FIXTURE_FRAMES), vocab)
    for frame, token in enumerate(STT_FIXTURE_FRAMES):
        planted[0, frame, token] = 10.0

    class Planted(torch.nn.Module):
        def __init__(self) -> None:
            super().__init__()
            self.register_buffer("logits", planted)

        def forward(self, x: torch.Tensor) -> torch.Tensor:
            return self.logits + x.sum() * 0.0

    data = _trace_bytes(Planted(), torch.zeros(1, 16000))
    write_asset(out, STT_FIXTURE_ID, data)
    return _speech_registry_entry(
        model_id=STT_FIXTURE_ID,
        display_name="Engine demo speech recognizer",
        task="stt",
        data=data,
        license_id="MIT",
        description="Planted CTC fixture; same frames for any waveform. Not a trained model.",
        labels=STT_FIXTURE_LABELS,
        size=1,
    )


def export_stt(out: Path, model_id: str = "wav2vec2-base-960h") -> str:
    """Trace Hugging Face wav2vec2-base-960h (Apache-2.0) with input normalization."""
    import torch
    from transformers import Wav2Vec2ForCTC, Wav2Vec2Processor

    name = "facebook/wav2vec2-base-960h"
    network = Wav2Vec2ForCTC.from_pretrained(name, torchscript=True).eval()
    vocab = Wav2Vec2Processor.from_pretrained(name).tokenizer.get_vocab()
    labels = [""] * len(vocab)
    for label, index in vocab.items():
        labels[index] = label

    class Normalized(torch.nn.Module):
        def __init__(self) -> None:
            super().__init__()
            self.network = network

        def forward(self, x: torch.Tensor) -> torch.Tensor:
            x = (x - x.mean()) / (x.std() + 1e-7)
            return self.network(x)[0]

    with torch.no_grad():
        data = _trace_bytes(Normalized().eval(), torch.randn(1, 48000))
    write_asset(out, model_id, data)
    return _speech_registry_entry(
        model_id=model_id,
        display_name="wav2vec2 base 960h (English CTC)",
        task="stt",
        data=data,
        license_id="Apache-2.0",
        description="facebook/wav2vec2-base-960h traced with waveform normalization; "
        "exported locally, not redistributed by this repository.",
        labels=labels,
        size=1,
    )


def export_classifier(out: Path, model_id: str = "mobilenet-v3-small") -> str:
    """Trace torchvision MobileNetV3-Small with ImageNet weights and normalization."""
    import torch
    from torchvision import models

    weights = models.MobileNet_V3_Small_Weights.IMAGENET1K_V1
    network = models.mobilenet_v3_small(weights=weights).eval()

    class Normalized(torch.nn.Module):
        def __init__(self) -> None:
            super().__init__()
            self.network = network
            self.register_buffer("mean", torch.tensor([0.485, 0.456, 0.406]).view(1, 3, 1, 1))
            self.register_buffer("std", torch.tensor([0.229, 0.224, 0.225]).view(1, 3, 1, 1))

        def forward(self, x: torch.Tensor) -> torch.Tensor:
            return self.network((x - self.mean) / self.std)

    data = _trace_bytes(Normalized().eval(), torch.zeros(1, 3, 224, 224))
    write_asset(out, model_id, data)
    return registry_entry(
        model_id=model_id,
        display_name="MobileNetV3-Small (ImageNet)",
        task="classification",
        data=data,
        license_id="BSD-3-Clause",
        description="torchvision MobileNetV3-Small IMAGENET1K_V1 traced with ImageNet "
        "normalization; exported locally, not redistributed by this repository.",
        labels=list(weights.meta["categories"]),
        size=224,
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "kind",
        choices=[
            "detector-fixture",
            "classifier",
            "stt-fixture",
            "stt",
            "tensor-fixture",
            "tts-fixture",
            "tts",
        ],
    )
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args(argv)
    from torviello_engine import tts_export

    exporter = {
        "tts-fixture": tts_export.export_tts_fixture,
        "tts": tts_export.export_tts,
        "detector-fixture": export_detector_fixture,
        "classifier": export_classifier,
        "stt-fixture": export_stt_fixture,
        "stt": export_stt,
        "tensor-fixture": export_tensor_fixture,
    }[args.kind]
    # Library chatter (weight download progress) must not pollute the TOML on stdout.
    with contextlib.redirect_stdout(sys.stderr):
        entry = exporter(args.out)
    sys.stdout.write(entry)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
