# Copyright (c) 2026 Torviello.
"""T-CUST-1: every candidate forward variant matches the plain model on the bench corpus."""

from __future__ import annotations

import hashlib
import json

import pytest
import torch
from benchlib import engine_assets
from benchlib.variants import (
    CORPUS_SIZE,
    build_variants,
    corpus_inputs,
    main,
    max_rel_err,
    parity_gate,
    write_variants,
)
from pipelines import registry

T_PARITY_REL = 5e-5


@pytest.fixture(scope="module")
def built(tmp_path_factory):
    return build_variants(tmp_path_factory.mktemp("variants"))


def test_the_corpus_has_twelve_real_images() -> None:
    images = corpus_inputs()
    assert len(images) == CORPUS_SIZE == 12
    assert all(x.shape == (1, 3, 224, 224) and x.dtype == torch.float32 for x in images)


def test_max_rel_err_is_zero_for_equal_and_sees_a_perturbation() -> None:
    a = torch.linspace(-3, 3, 1000)
    assert max_rel_err(a, a.clone()) == 0.0
    b = a.clone()
    b[7] += 1e-3
    assert max_rel_err(b, a) > T_PARITY_REL


def test_t_cust_1_each_variant_is_within_relative_5e_5_of_plain(built) -> None:
    variants, unsupported = built
    assert "plain" in variants and "cl_frozen_ofi" in variants
    errs = parity_gate(variants, corpus_inputs())
    assert set(errs) == set(variants) - {"plain"}
    assert all(e <= T_PARITY_REL for e in errs.values()), errs
    assert all(isinstance(reason, str) and reason for reason in unsupported.values())


def test_f1_a_perturbed_variant_is_rejected_by_the_gate(built) -> None:
    variants, _ = built
    plain = variants["plain"]
    broken = {"plain": plain, "broken": lambda x: plain(x) * (1 + 1e-3)}
    assert parity_gate(broken, corpus_inputs())["broken"] > T_PARITY_REL


# ---- C1: the verified variants as files (ticket 0065, Task 1) ----

FILE_VARIANTS = {"frozen", "fused", "channels_last", "channels_last_traced"}


@pytest.fixture(scope="module")
def written(tmp_path_factory):
    root = tmp_path_factory.mktemp("fixtures")
    return root, write_variants(root)


def _sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def test_the_tool_writes_four_verified_variants_next_to_the_plain_asset(written) -> None:
    root, result = written
    assert set(result.written) == FILE_VARIANTS and not result.rejected
    assert all(err <= T_PARITY_REL for err in result.parity.values()), result.parity
    manifest = json.loads((root / "manifest.json").read_text())
    for variant in FILE_VARIANTS:
        path = root / "resnet18" / registry.RESNET_VARIANT_FILES[variant]
        entry = manifest["files"][f"resnet18/{path.name}"]
        assert entry["sha256"] == _sha(path) and entry["bytes"] == path.stat().st_size
        assert entry["variant"] == variant and entry["format"] == "torchscript"
    assert (root / "resnet18" / "resnet18.pt").exists()
    assert manifest["files"]["resnet18/resnet18.pt"]["sha256"] == _sha(
        root / "resnet18" / "resnet18.pt"
    )


def test_the_written_files_load_and_match_plain_within_t_parity(written) -> None:
    root, _ = written
    plain = torch.jit.load(str(root / "resnet18" / "resnet18.pt")).eval()
    x = corpus_inputs()[0]
    with torch.inference_mode():
        want = plain(x)
        for variant in FILE_VARIANTS:
            module = torch.jit.load(str(root / "resnet18" / registry.RESNET_VARIANT_FILES[variant]))
            assert max_rel_err(module.eval()(x), want) <= T_PARITY_REL, variant


def test_f1_a_variant_that_fails_parity_is_not_written_and_the_run_exits_non_zero(
    tmp_path,
) -> None:
    built, unsupported = build_variants(tmp_path / "work")
    built["channels_last"].fc.bias.data[0] += 1.0  # one perturbed weight
    root = tmp_path / "fixtures"
    assert main(root, built=(built, unsupported)) == 1
    result = write_variants(root, built=(built, unsupported))
    assert set(result.rejected) == {"channels_last_traced"}
    assert result.rejected["channels_last_traced"] > T_PARITY_REL
    assert not (root / "resnet18" / "resnet18.channels_last_traced.pt").exists()
    files = json.loads((root / "manifest.json").read_text())["files"]
    assert "resnet18/resnet18.channels_last_traced.pt" not in files
    assert (root / "resnet18" / "resnet18.fused.pt").exists()


def test_t_cust_3_every_torch_contender_resolves_the_same_asset_for_a_variant(
    written, monkeypatch
) -> None:
    root, _ = written
    monkeypatch.setattr(registry, "fixtures_dir", lambda: root)
    for variant in ("plain", *FILE_VARIANTS):
        monkeypatch.setenv("BENCH_MODEL_VARIANT", variant)
        resolved = {
            _sha(registry.torchscript_path(registry.BENCH_RESNET))
            for _ in registry.TORCH_CONTENDER_FILES
        }
        assert len(resolved) == 1
    sources = [
        (registry.BENCH_ROOT / "contenders" / f).read_text() for f in registry.TORCH_CONTENDER_FILES
    ]
    # one shared resolver: no contender loads TorchScript or picks a file by itself
    assert all("pipelines.runtime import" in s and "TorchRuntime" in s for s in sources)
    assert not any("torch.jit.load" in s or "resnet18" in s for s in sources)
    monkeypatch.setenv("BENCH_MODEL_VARIANT", "bogus")
    with pytest.raises(ValueError, match="bogus"):
        registry.torchscript_path(registry.BENCH_RESNET)


def test_the_engine_model_root_stages_every_variant_with_the_digest_of_the_file(
    written, monkeypatch, tmp_path
) -> None:
    root, _ = written
    monkeypatch.setattr(registry, "fixtures_dir", lambda: root)
    models, _registry = engine_assets.build(tmp_path)
    directory = models / registry.BENCH_RESNET
    manifest = json.loads((directory / "manifest.json").read_text())
    assert set(manifest["variants"]) == FILE_VARIANTS
    for variant, entry in manifest["variants"].items():
        assert entry["digest"] == f"sha256:{_sha(directory / entry['file'])}"
        assert _sha(directory / entry["file"]) == _sha(
            root / "resnet18" / registry.RESNET_VARIANT_FILES[variant]
        )
