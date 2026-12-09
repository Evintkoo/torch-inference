# Copyright (c) 2026 Torviello.
"""Model ids, specs (labels, input shapes) and file locations, from the engine's registry."""

from __future__ import annotations

import json
import os
import tomllib
from dataclasses import dataclass
from pathlib import Path

# pipelines -> _shared -> contenders -> benchmarks -> torviello-bench -> repository root
REPO_ROOT = Path(__file__).resolve().parents[5]
BENCH_ROOT = REPO_ROOT / "torviello-bench" / "benchmarks"
ENGINE_MODELS_DIR = REPO_ROOT / "torviello-engine" / "models"
ENGINE_REGISTRY = REPO_ROOT / "torviello-engine" / "config" / "model-registry.toml"

DEMO_CLASSIFIER = "engine-demo-torchscript"
DEMO_AFFINE = "engine-demo-affine"
DEMO_DETECTOR = "engine-demo-detector"
DEMO_STT = "engine-demo-stt"
DEMO_TTS = "engine-demo-tts"
TENSOR_MODEL = "engine-demo-tensor"  # JSON linear classifier (format torviello-tensor-v1)
BENCH_RESNET = "bench-resnet18"

ENGINE_TORCHSCRIPT = (DEMO_CLASSIFIER, DEMO_AFFINE, DEMO_DETECTOR, DEMO_STT, DEMO_TTS)
ALL_MODELS = ENGINE_TORCHSCRIPT + (TENSOR_MODEL, BENCH_RESNET)

TASK_CLASSIFICATION = "classification"
TASK_DETECTION = "detection"
TASK_TENSOR = "tensor"
TASK_SYNTHESIS = "tts"
TASK_TRANSCRIPTION = "stt"

RESNET_CLASSES = 1000
RESNET_SIZE = 224
# Asset file of each ResNet-18 variant (ticket 0065, C1). The engine serves plain, frozen,
# channels_last (channels-last weights, frozen, optimize_for_inference) and fused (frozen,
# optimize_for_inference); channels_last_traced (channels-last, not frozen) is bench-only.
RESNET_VARIANT_FILES = {
    "plain": "resnet18.pt",
    "frozen": "resnet18.frozen.pt",
    "fused": "resnet18.fused.pt",
    "channels_last": "resnet18.channels_last.pt",
    "channels_last_traced": "resnet18.channels_last_traced.pt",
}
# Every torch contender builds its runtime with `pipelines.runtime.TorchRuntime`, so the variant
# is chosen in `torchscript_path` and nowhere else (T-CUST-3). Paths relative to `contenders/`.
TORCH_CONTENDER_FILES = (
    "fastapi_app/server.py",
    "litserve_app/server.py",
    "bentoml_app/service.py",
    "torchserve_app/torchserve_handler.py",
)


@dataclass(frozen=True)
class ModelSpec:
    model_id: str
    task: str
    format: str
    labels: tuple[str, ...]
    channels: int = 3
    height: int = 32
    width: int = 32
    sample_rate: int = 16_000
    language: str | None = None


def fixtures_dir() -> Path:
    return BENCH_ROOT / "fixtures" / "models"


def model_variant() -> str:
    """The ResNet-18 variant every torch contender serves: `BENCH_MODEL_VARIANT`, default plain."""
    return os.environ.get("BENCH_MODEL_VARIANT", "plain")


def torchscript_path(model_id: str, variant: str | None = None) -> Path:
    if model_id == BENCH_RESNET:
        variant = variant or model_variant()
        if variant not in RESNET_VARIANT_FILES:
            raise ValueError(
                f"unknown resnet18 variant {variant!r}; choose {list(RESNET_VARIANT_FILES)}"
            )
        return fixtures_dir() / "resnet18" / RESNET_VARIANT_FILES[variant]
    return ENGINE_MODELS_DIR / model_id / "asset.bin"


def onnx_path(model_id: str) -> Path:
    if model_id == BENCH_RESNET:
        return fixtures_dir() / "resnet18" / "resnet18.onnx"
    return fixtures_dir() / f"{model_id}.onnx"


def tensor_model_json() -> dict[str, object]:
    return json.loads((ENGINE_MODELS_DIR / TENSOR_MODEL / "asset.bin").read_text())


def _engine_records() -> dict[str, dict[str, object]]:
    with ENGINE_REGISTRY.open("rb") as handle:
        return {record["id"]: record for record in tomllib.load(handle)["models"]}


def spec(model_id: str) -> ModelSpec:
    if model_id == BENCH_RESNET:
        return ModelSpec(
            model_id,
            TASK_CLASSIFICATION,
            "torchscript",
            tuple(f"class-{index:04d}" for index in range(RESNET_CLASSES)),
            3,
            RESNET_SIZE,
            RESNET_SIZE,
        )
    if model_id == TENSOR_MODEL:
        model = tensor_model_json()
        return ModelSpec(
            model_id,
            TASK_CLASSIFICATION,
            "torviello-tensor-v1",
            tuple(model["classes"]),
            1,
            1,
            int(model["input_dim"]),
        )
    record = _engine_records()[model_id]
    return ModelSpec(
        model_id,
        str(record["task"]),
        str(record["format"]),
        tuple(record.get("labels", [])),
        int(record.get("input_channels", 3)),
        int(record.get("input_height", 32)),
        int(record.get("input_width", 32)),
        int(record.get("sample_rate", 16_000)),
        record.get("language"),
    )
