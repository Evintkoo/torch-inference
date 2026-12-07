# Copyright (c) 2026 Torviello.
"""A private model root and registry for the engine: every demo model plus the bench ResNet-18."""

from __future__ import annotations

import hashlib
import json
import shutil
from pathlib import Path

from pipelines import registry


def _stage_variants(directory: Path) -> dict[str, dict[str, object]]:
    """Copy each written variant next to `asset.bin` and describe it for the engine manifest."""
    variants: dict[str, dict[str, object]] = {}
    for variant in registry.RESNET_VARIANT_FILES:
        source = registry.torchscript_path(registry.BENCH_RESNET, variant)
        if variant == "plain" or not source.exists():
            continue
        target = directory / f"asset.{variant}.bin"
        shutil.copyfile(source, target)
        variants[variant] = {
            "file": target.name,
            "digest": f"sha256:{hashlib.sha256(target.read_bytes()).hexdigest()}",
            "size_bytes": target.stat().st_size,
        }
    return variants


def build(work: Path, onnx: bool = False) -> tuple[Path, Path]:
    """Return `(model_root, registry_path)` under `work`, copied from the checked-in models.

    With `onnx`, the bench ResNet-18 is the `.onnx` asset registered with format `onnx`.
    """
    root = work / "models"
    root.mkdir(parents=True, exist_ok=True)
    for model_id in registry.ENGINE_TORCHSCRIPT + (registry.TENSOR_MODEL,):
        shutil.copytree(registry.ENGINE_MODELS_DIR / model_id, root / model_id, dirs_exist_ok=True)
    resnet = (
        registry.onnx_path(registry.BENCH_RESNET)
        if onnx
        else registry.torchscript_path(registry.BENCH_RESNET, "plain")
    )
    directory = root / registry.BENCH_RESNET
    directory.mkdir(exist_ok=True)
    shutil.copyfile(resnet, directory / "asset.bin")
    digest = hashlib.sha256(resnet.read_bytes()).hexdigest()
    manifest = {
        "model_id": registry.BENCH_RESNET,
        "digest": f"sha256:{digest}",
        "size_bytes": resnet.stat().st_size,
        "activated_at": 1,
        "variants": {} if onnx else _stage_variants(directory),
    }
    (directory / "manifest.json").write_text(json.dumps(manifest))
    labels = ", ".join(f'"{label}"' for label in registry.spec(registry.BENCH_RESNET).labels)
    fmt, ext = ("onnx", "onnx") if onnx else ("torchscript", "pt")
    entry = f"""
[[models]]
id = "{registry.BENCH_RESNET}"
display_name = "Bench ResNet-18 (seeded random weights)"
version = "1.0.0"
task = "classification"
format = "{fmt}"
size_bytes = {resnet.stat().st_size}
content_hash = "sha256:{digest}"
source_url = "https://models.torviello.local/bench-resnet18-1.0.0.{ext}"
license = "Apache-2.0"
description = "Seeded random-weight ResNet-18 for the competitive benchmark."
backend_requirements = ["cpu"]
input_channels = 3
input_height = 224
input_width = 224
labels = [{labels}]
"""
    registry_path = work / "model-registry.toml"
    registry_path.write_text(
        registry.ENGINE_REGISTRY.read_text(encoding="utf-8") + entry, encoding="utf-8"
    )
    return root, registry_path
