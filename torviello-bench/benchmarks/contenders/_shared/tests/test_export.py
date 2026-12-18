# Copyright (c) 2026 Torviello.
"""ONNX exports: digests match the manifest and ORT agrees with TorchScript."""

from __future__ import annotations

import hashlib
import json
import logging

import numpy as np
import pytest
from pipelines import corpus, export_models, registry
from pipelines.runtime import OrtRuntime, TorchRuntime

LOG = logging.getLogger(__name__)

ORT_TOLERANCE = 1e-4


def test_manifest_digests_match_files():
    manifest = json.loads((registry.fixtures_dir() / "manifest.json").read_text())
    assert manifest["opset"] == export_models.OPSET
    for name, entry in manifest["files"].items():
        path = registry.fixtures_dir() / name
        assert hashlib.sha256(path.read_bytes()).hexdigest() == entry["sha256"], name
    assert {
        registry.DEMO_CLASSIFIER,
        "engine-demo-affine",
        "engine-demo-detector",
        "engine-demo-stt",
        "engine-demo-tts",
        registry.TENSOR_MODEL,
    } <= {n.split("/")[-1].removesuffix(".onnx") for n in manifest["files"]}


@pytest.mark.parametrize("model_id", list(registry.ALL_MODELS))
def test_onnx_matches_torchscript_on_the_corpus(model_id):
    torch_runtime, ort_runtime = TorchRuntime(threads=1), OrtRuntime(threads=1)
    worst = 0.0
    for sample in corpus.model_inputs(model_id):
        left, right = torch_runtime.forward(model_id, sample), ort_runtime.forward(model_id, sample)
        assert left.shape == right.shape
        worst = max(worst, float(np.abs(left - right).max()))
    LOG.info(f"onnx parity {model_id}: max abs diff {worst:.3g}")
    assert worst <= ORT_TOLERANCE


def _resnet_outputs(path, samples):
    import torch

    module = torch.jit.load(str(path)).eval()
    with torch.no_grad():
        return [module(torch.from_numpy(sample)).numpy() for sample in samples]


@pytest.mark.parametrize("variant", ["frozen", "channels_last"])
def test_t_lever_asset_variants_match_the_plain_resnet(variant, tmp_path):
    """T-LEVER-1 and T-LEVER-3: a lever asset keeps outputs within the frozen parity tolerance."""
    from benchlib.parity import T_PARITY

    samples = corpus.model_inputs(registry.BENCH_RESNET)
    plain = _resnet_outputs(export_models.build_resnet18(tmp_path / "plain"), samples)
    other = _resnet_outputs(
        export_models.build_resnet18(tmp_path / variant, variant=variant), samples
    )
    worst = max(float(np.abs(a - b).max()) for a, b in zip(plain, other, strict=True))
    LOG.info(f"resnet18 {variant} vs plain: max abs diff {worst:.3g}")
    assert worst <= T_PARITY


def test_t_lever_2_an_unknown_variant_is_refused(tmp_path):
    """An asset variant is a named, closed set; nothing else may produce a ResNet asset."""
    with pytest.raises(ValueError, match="variant"):
        export_models.build_resnet18(tmp_path, variant="int8")
