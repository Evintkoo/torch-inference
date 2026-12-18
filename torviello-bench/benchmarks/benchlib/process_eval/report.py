# Copyright (c) 2026 Torviello.
"""Assemble a report directory: annotated inventory JSON + the Excel workbook.

  python -m benchlib.process_eval.report <report dir> <raw inventory json>

Reads `<report dir>/results.json` (written by `run`), writes `inventory.json`,
`engine-process-evaluation.xlsx` and its Markdown copy `engine-process-evaluation.md` next to it.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

from benchlib.process_eval import charts, mapping, markdown, workbook


def summary_rows(
    meta: dict[str, object], inventory: list[dict[str, object]]
) -> list[tuple[str, str]]:
    kinds: dict[str, int] = {}
    for row in inventory:
        kinds[str(row["measurement"])] = kinds.get(str(row["measurement"]), 0) + 1
    load_start, load_end = meta["load_avg_at_start"], meta["load_avg_at_end"]
    return [
        ("Date", str(meta["date"])),
        (
            "Host",
            f"{meta['chip']}, {meta['logical_cpus']} logical CPUs, {meta['ram_gib']} GiB, {meta['os']}",
        ),
        ("Engine binary", f"{meta['binary']} (sha256 {meta['binary_sha256']})"),
        ("Build", str(meta.get("build", "not recorded"))),
        ("Revision", str(meta["git_commit"])),
        ("libtorch", str(meta["libtorch_lib"])),
        (
            "Host load (1/5/15 min)",
            f"start {tuple(round(x, 1) for x in load_start)}; end {tuple(round(x, 1) for x in load_end)}",
        ),
        (
            "Inventory",
            f"{len(inventory)} processes. "
            + "; ".join(f"{k}: {v}" for k, v in sorted(kinds.items())),
        ),
        (
            "Method",
            "Black-box: the release binary is started with the bench's own engine assets (6 demo models + "
            "seeded ResNet-18), HS256 auth on, rate limit raised. Each operation runs N times sequentially on "
            "one keep-alive connection after a warmup. Wall = client round trip. Engine CPU = engine user+system "
            "time delta over the window / N. CPU util = that delta / window wall (100% = one core). RSS sampled "
            "every 2 ms; delta = peak minus RSS at window start.",
        ),
        (
            "Stages sheet",
            "A second engine with RUST_LOG=torviello_engine=debug and TORCH_PREPARE_SLOTS=4 replays the "
            "inference rows; its inference_timing (wait_us = admitted to the start of the permit work, run_us = the permit work: for classify "
            "with prepare slots that is forward + softmax + top-k; for detect, stt and tts it also includes decode; "
            "On /infer the forward runs before the permit step, so its wait covers parse + forward and its permit work is response encoding.) and "
            "prepare_done (classify decode to tensor) events split each request. Phase B is a separate engine "
            "run, so its client wall differs from the Evaluation sheet's. Debug logging is never on for the Evaluation sheet.",
        ),
        (
            "Reading the Inventory sheet",
            "Direct = the Eval row measures exactly this process. Stage = the process runs "
            "inside the Eval row; its cost is part of that row, not separable without a "
            "rebuild. Green cells are looked up from the Evaluation sheet by Eval ID.",
        ),
        (
            "Not measured",
            "OIDC (needs an issuer), https/Hugging Face acquisition (network), persistence and telemetry "
            "(not compiled in), metal/vulkan/onnx/freeze-shim (not compiled in), unwired code.",
        ),
        ("Caveat", "Single host, single run; not a release decision or a competitive claim."),
    ]


def main() -> None:
    out, raw = Path(sys.argv[1]), Path(sys.argv[2])
    inventory = mapping.annotate(json.loads(raw.read_text()))
    (out / "inventory.json").write_text(json.dumps(inventory, indent=2))
    results = json.loads((out / "results.json").read_text())
    results["meta"]["summary_rows"] = summary_rows(results["meta"], inventory)
    images = [out / "media" / name for name in charts.build(out) if name.endswith(".png")]
    staged = out / ".workbook-input.json"
    staged.write_text(json.dumps(results))
    try:
        workbook.build(
            staged,
            out / "inventory.json",
            out / "engine-process-evaluation.xlsx",
            out / "scaling.json",
            images,
        )
    finally:
        staged.unlink()
    scaling = (
        json.loads((out / "scaling.json").read_text()) if (out / "scaling.json").exists() else None
    )
    (out / "engine-process-evaluation.md").write_text(
        markdown.render(results, inventory, scaling, [i.name for i in images])
    )


if __name__ == "__main__":
    main()
