# Copyright (c) 2026 Torviello.
"""Export every engine model, plus a seeded ResNet-18, to ONNX with a digest manifest.

Run: `uv run --project torviello-bench/benchmarks/contenders/_shared \
    python -m pipelines.export_models`
"""

from __future__ import annotations

import hashlib
import json
import sys
import warnings
from pathlib import Path

import numpy as np

from . import corpus, registry
from .runtime import OrtRuntime, TorchRuntime, _linear_classifier_module

OPSET = 17
SEED = 0
# input name, dynamic axes per input and per output; `unranked` clears the declared rank
_LAYOUT = {
    registry.DEMO_CLASSIFIER: ({0: "batch"}, {0: "batch"}, False),
    registry.BENCH_RESNET: ({0: "batch"}, {0: "batch"}, False),
    registry.TENSOR_MODEL: ({0: "batch"}, {0: "batch"}, False),
    registry.DEMO_AFFINE: ({i: f"d{i}" for i in range(2)}, {i: f"d{i}" for i in range(2)}, True),
    registry.DEMO_DETECTOR: ({}, {}, False),
    registry.DEMO_STT: ({1: "samples"}, {}, False),
    registry.DEMO_TTS: ({1: "tokens"}, {1: "samples"}, False),
}


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


RESNET_VARIANTS = ("plain", "frozen", "channels_last")


def build_resnet18(directory: Path, variant: str = "plain") -> Path:
    """Seeded random-weight torchvision ResNet-18, traced to TorchScript at 224x224.

    `frozen` folds conv and batchnorm and freezes the graph for inference; `channels_last`
    does that on channels-last weights. Both keep outputs within the parity tolerance.
    """
    if variant not in RESNET_VARIANTS:
        raise ValueError(f"unknown resnet18 variant {variant!r}; choose from {RESNET_VARIANTS}")
    import torch
    import torchvision

    torch.manual_seed(SEED)
    model = torchvision.models.resnet18(weights=None, num_classes=registry.RESNET_CLASSES).eval()
    if variant == "channels_last":
        model = model.to(memory_format=torch.channels_last)
    example = torch.zeros(1, 3, registry.RESNET_SIZE, registry.RESNET_SIZE)
    with torch.no_grad():
        traced = torch.jit.trace(model, example)
        if variant != "plain":
            traced = torch.jit.optimize_for_inference(torch.jit.freeze(traced.eval()))
    directory.mkdir(parents=True, exist_ok=True)
    path = directory / "resnet18.pt"
    traced.save(str(path))
    return path


def _example(model_id: str) -> np.ndarray:
    return corpus.model_inputs(model_id)[0]


def export_one(model_id: str, destination: Path) -> None:
    import onnx
    import torch

    if model_id == registry.TENSOR_MODEL:
        module = _linear_classifier_module()
    else:
        module = torch.jit.load(str(registry.torchscript_path(model_id)), map_location="cpu")
    inputs, outputs, unranked = _LAYOUT[model_id]
    destination.parent.mkdir(parents=True, exist_ok=True)
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        torch.onnx.export(
            module,
            (torch.from_numpy(_example(model_id)),),
            str(destination),
            input_names=["input"],
            output_names=["output"],
            opset_version=OPSET,
            dynamo=False,
            dynamic_axes={"input": inputs, "output": outputs} if inputs or outputs else None,
        )
    graph = onnx.load(str(destination))
    if unranked:  # elementwise model: any rank is valid, so do not declare one
        for value in (*graph.graph.input, *graph.graph.output):
            value.type.tensor_type.ClearField("shape")
    else:
        onnx.checker.check_model(
            graph
        )  # an unranked input is valid for ORT but not for the checker
    onnx.save(graph, str(destination))


def parity(model_id: str) -> float:
    """Largest absolute difference between ORT and torch over the corpus inputs of the model."""
    torch_runtime, ort_runtime = TorchRuntime(threads=1), OrtRuntime(threads=1)
    return max(
        float(
            np.abs(
                torch_runtime.forward(model_id, sample) - ort_runtime.forward(model_id, sample)
            ).max()
        )
        for sample in corpus.model_inputs(model_id)
    )


def export_all(root: Path | None = None, resnet_variant: str = "plain") -> dict[str, object]:
    import onnx
    import onnxruntime
    import torch
    import torchvision

    root = root or registry.fixtures_dir()
    resnet = build_resnet18(root / "resnet18", variant=resnet_variant)
    files: dict[str, dict[str, object]] = {}
    parities: dict[str, float] = {}
    for model_id in registry.ALL_MODELS:
        destination = root / registry.onnx_path(model_id).relative_to(registry.fixtures_dir())
        export_one(model_id, destination)
        parities[model_id] = parity(model_id)
    for model_id in registry.ALL_MODELS:
        onnx_file = registry.onnx_path(model_id)
        files[str(onnx_file.relative_to(root))] = {
            "sha256": sha256(onnx_file),
            "bytes": onnx_file.stat().st_size,
            "model_id": model_id,
            "format": "onnx",
        }
    files[str(resnet.relative_to(root))] = {
        "sha256": sha256(resnet),
        "bytes": resnet.stat().st_size,
        "model_id": registry.BENCH_RESNET,
        "format": "torchscript",
    }
    manifest = {
        "opset": OPSET,
        "exporter": "torch.onnx.export (TorchScript exporter, dynamo=False)",
        "versions": {
            "torch": torch.__version__,
            "torchvision": torchvision.__version__,
            "onnx": onnx.__version__,
            "onnxruntime": onnxruntime.__version__,
            "numpy": np.__version__,
        },
        "resnet18": {
            "seed": SEED,
            "classes": registry.RESNET_CLASSES,
            "input": [1, 3, registry.RESNET_SIZE, registry.RESNET_SIZE],
        },
        "engine_asset_sha256": {
            m: sha256(registry.torchscript_path(m)) for m in registry.ENGINE_TORCHSCRIPT
        }
        | {
            registry.TENSOR_MODEL: sha256(
                registry.ENGINE_MODELS_DIR / registry.TENSOR_MODEL / "asset.bin"
            )
        },
        "files": files,
        "parity_max_abs_diff": parities,
    }
    (root / "manifest.json").write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    resnet_files = {k: v for k, v in files.items() if k.startswith("resnet18/")}
    (root / "resnet18" / "manifest.json").write_text(
        json.dumps({"seed": SEED, "opset": OPSET, "files": resnet_files}, indent=2, sort_keys=True)
        + "\n"
    )
    return manifest


if __name__ == "__main__":
    variant = sys.argv[1] if len(sys.argv) > 1 else "plain"
    sys.stdout.write(
        json.dumps(export_all(resnet_variant=variant), indent=2, sort_keys=True) + "\n"
    )
