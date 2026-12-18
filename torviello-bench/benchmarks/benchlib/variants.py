# Copyright (c) 2026 Torviello.
"""ResNet-18 forward variants for the compute spike (T-CUST-1): builders and the parity gate.

Every variant maps an NCHW float32 batch to logits and is built from the same seeded weights as
the shipped asset (`pipelines.export_models.build_resnet18`). A variant that cannot be built on
this libtorch is reported as unsupported with the reason, never skipped silently.
"""

from __future__ import annotations

import hashlib
import io
import json
import sys
import tempfile
from collections.abc import Callable
from dataclasses import dataclass, field
from pathlib import Path

import torch
from PIL import Image
from pipelines import corpus, export_models, imaging, registry

Forward = Callable[[torch.Tensor], torch.Tensor]
CORPUS_SIZE = 12
T_PARITY = 5e-5
# in-memory variant name from `build_variants` -> variant name of the asset file (registry)
FILE_VARIANTS = {
    "frozen": "frozen",
    "frozen_ofi": "fused",
    "cl_frozen_ofi": "channels_last",
    "channels_last": "channels_last_traced",
}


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


@dataclass
class Written:
    written: dict[str, str] = field(default_factory=dict)  # variant -> sha256 of its file
    rejected: dict[str, float] = field(default_factory=dict)  # variant -> relative error
    parity: dict[str, float] = field(default_factory=dict)  # written variant -> relative error


def _record(root: Path, entries: dict[str, dict[str, object]]) -> None:
    """Add `entries` (keyed by file name under resnet18/) to both manifests, keeping the rest."""
    for path, prefix in (
        (root / "manifest.json", "resnet18/"),
        (root / "resnet18" / "manifest.json", "resnet18/"),
    ):
        manifest = json.loads(path.read_text()) if path.exists() else {"files": {}}
        manifest["files"].update({f"{prefix}{name}": entry for name, entry in entries.items()})
        path.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")


def write_variants(
    root: Path | None = None,
    built: tuple[dict[str, Forward], dict[str, str]] | None = None,
) -> Written:
    """Write the verified variants as TorchScript files next to the plain asset.

    A variant is written only if its worst relative error against `plain` on the corpus is within
    T_PARITY; its sha256 goes into `manifest.json` (and `resnet18/manifest.json`) beside the plain
    entry. A rejected variant leaves no file and no manifest entry.
    """
    root = root or registry.fixtures_dir()
    directory = root / "resnet18"
    directory.mkdir(parents=True, exist_ok=True)
    if built is None:
        with tempfile.TemporaryDirectory() as work:
            return write_variants(root, build_variants(Path(work)))
    variants, _ = built
    errors = parity_gate(variants, corpus_inputs())
    result = Written()
    entries: dict[str, dict[str, object]] = {}
    plain = directory / registry.RESNET_VARIANT_FILES["plain"]
    if not plain.exists():
        variants["plain"].save(str(plain))
        entries[plain.name] = _entry(plain, "plain")
    for name, variant in FILE_VARIANTS.items():
        if errors[name] > T_PARITY:
            result.rejected[variant] = errors[name]
            continue
        path = directory / registry.RESNET_VARIANT_FILES[variant]
        variants[name].save(str(path))
        entries[path.name] = _entry(path, variant)
        result.written[variant] = entries[path.name]["sha256"]
        result.parity[variant] = errors[name]
    _record(root, entries)
    return result


def _entry(path: Path, variant: str) -> dict[str, object]:
    return {
        "bytes": path.stat().st_size,
        "format": "torchscript",
        "model_id": registry.BENCH_RESNET,
        "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
        "variant": variant,
    }


def main(root: Path | None = None, built=None) -> int:
    """Write the variants; exit status 1 when any variant failed the parity gate."""
    result = write_variants(root, built)
    for variant, sha in result.written.items():
        sys.stdout.write(f"wrote {variant} sha256={sha} rel_err={result.parity[variant]:.3g}\n")
    for variant, error in result.rejected.items():
        sys.stderr.write(f"REJECTED {variant}: rel_err={error:.3g} > T_PARITY {T_PARITY}\n")
    return 1 if result.rejected else 0


if __name__ == "__main__":
    sys.exit(main())
