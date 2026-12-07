# Copyright (c) 2026 Torviello.
"""ResNet-18 forward variants for the compute spike (T-CUST-1): builders and the parity gate.

Every variant maps an NCHW float32 batch to logits and is built from the same seeded weights as
the shipped asset (`pipelines.export_models.build_resnet18`). A variant that cannot be built on
this libtorch is reported as unsupported with the reason, never skipped silently.
"""

from __future__ import annotations

import io
from collections.abc import Callable
from pathlib import Path

import torch
from PIL import Image
from pipelines import corpus, export_models, imaging, registry

Forward = Callable[[torch.Tensor], torch.Tensor]
CORPUS_SIZE = 12


def corpus_inputs() -> list[torch.Tensor]:
    """12 single-image inputs: 8 structured, 3 flat (black, grey, white), 1 from another salt."""
    spec = registry.spec(registry.BENCH_RESNET)
    side = spec.height
    blobs = [corpus.png_image(i, side, salt=7) for i in range(8)]
    blobs += [corpus.flat_png(v, side) for v in (0, 128, 255)] + [corpus.png_image(0, side, salt=9)]
    return [
        torch.from_numpy(imaging.normalize(Image.open(io.BytesIO(b)), spec)[None]) for b in blobs
    ]


def max_rel_err(observed: torch.Tensor, reference: torch.Tensor) -> float:
    """Largest absolute logit difference over the largest absolute reference logit."""
    diff = (observed.double() - reference.double()).abs().max()
    return float(diff / reference.double().abs().max().clamp_min(1e-30))


def _eager_resnet():
    import torchvision

    torch.manual_seed(export_models.SEED)
    return torchvision.models.resnet18(weights=None, num_classes=registry.RESNET_CLASSES).eval()


def _load(path: Path) -> torch.jit.ScriptModule:
    return torch.jit.load(str(path)).eval()


def build_variants(workdir: Path) -> tuple[dict[str, Forward], dict[str, str]]:
    """(buildable variants, unsupported variant -> reason). `plain` is the reference."""
    out: dict[str, Forward] = {}
    out["plain"] = _load(export_models.build_resnet18(workdir / "plain"))
    with torch.no_grad():
        out["frozen"] = torch.jit.freeze(_load(export_models.build_resnet18(workdir / "plain2")))
        out["frozen_ofi"] = _load(export_models.build_resnet18(workdir / "frozen", "frozen"))
        cl = _eager_resnet().to(memory_format=torch.channels_last)
        example = torch.zeros(1, 3, registry.RESNET_SIZE, registry.RESNET_SIZE)
        out["channels_last"] = torch.jit.trace(cl, example).eval()
    out["cl_frozen_ofi"] = _load(export_models.build_resnet18(workdir / "cl", "channels_last"))
    unsupported: dict[str, str] = {}
    try:
        from torch.utils import mkldnn

        mk = mkldnn.to_mkldnn(_eager_resnet())
        out["mkldnn"] = lambda x: mk(x.to_mkldnn()).to_dense()
        out["mkldnn"](example)  # conversion can succeed and the first call still fail
    except Exception as error:  # noqa: BLE001 - any failure is the honest "unsupported" answer
        out.pop("mkldnn", None)
        unsupported["mkldnn"] = f"{type(error).__name__}: {error}"[:200]
    return out, unsupported


def parity_gate(variants: dict[str, Forward], inputs: list[torch.Tensor]) -> dict[str, float]:
    """Worst relative error of each non-reference variant against `plain` over the inputs."""
    reference = variants["plain"]
    worst = {name: 0.0 for name in variants if name != "plain"}
    with torch.inference_mode():
        for x in inputs:
            want = reference(x)
            for name in worst:
                worst[name] = max(worst[name], max_rel_err(variants[name](x), want))
    return worst
