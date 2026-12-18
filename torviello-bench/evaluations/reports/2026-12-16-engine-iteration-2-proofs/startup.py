# Copyright (c) 2026 Torviello.
"""Recheck of E01 (process start: spawn to /health/live 200): `--restarts` fresh processes per run via the harness lifecycle()."""

import argparse
import json
import shutil
import sys
import tempfile
from pathlib import Path

from benchlib.process_eval import run as R

ap = argparse.ArgumentParser()
ap.add_argument("--binary", type=Path)
ap.add_argument("--out", type=Path)
ap.add_argument("--restarts", type=int, default=20)
R.add_gate_args(ap)
a = ap.parse_args()
if R.gate(a) is None:
    sys.exit(3)
lib = str(Path.home() / ".cache/torviello/libtorch/torch/lib")
root = Path(tempfile.mkdtemp(prefix="startup-"))
rows = {r.process_id: r for r in R.lifecycle(a.binary.resolve(), root, lib, a.restarts)}
a.out.mkdir(parents=True, exist_ok=True)
(a.out / "startup.json").write_text(
    json.dumps(
        {
            k: {"wall_ms_p50": rows[k].wall_ms_p50, "cpu_ms_per_op": rows[k].cpu_ms_per_op}
            for k in ("E01",)
        }
    )
)
shutil.rmtree(root, ignore_errors=True)
