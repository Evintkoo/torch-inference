# Copyright (c) 2026 Torviello.
"""Recheck of the model load/unload rows (E12..E15, E21..E25) that were SLOWER in batch 1: 150 load+unload cycles of each demo model on one engine, per-model medians of load and unload wall."""

import argparse
import json
import shutil
import statistics as S
import sys
import tempfile
import time
from pathlib import Path

from benchlib.process_eval import run as R

ap = argparse.ArgumentParser()
ap.add_argument("--binary", type=Path)
ap.add_argument("--out", type=Path)
R.add_gate_args(ap)
a = ap.parse_args()
if R.gate(a) is None:
    sys.exit(3)
lib = str(Path.home() / ".cache/torviello/libtorch/torch/lib")
root = Path(tempfile.mkdtemp(prefix="lifecycle-"))
eng = R.start_engine(a.binary.resolve(), root / "main", lib, {})
c = R.Http(eng.port)
time.sleep(3)
H = eng.headers
out = {}
for m in R.ALL_MODELS:
    if m == "bench-resnet18":
        continue
    lw, uw, lc, uc = [], [], [], []
    for _ in range(150):
        c0 = R.cpu_seconds(eng.ps)
        t = time.perf_counter()
        s, _ = c.call("POST", f"/models/{m}/load", headers=H)
        lw.append((time.perf_counter() - t) * 1000)
        c1 = R.cpu_seconds(eng.ps)
        lc.append((c1 - c0) * 1000)
        t = time.perf_counter()
        c.call("POST", f"/models/{m}/unload", headers=H)
        uw.append((time.perf_counter() - t) * 1000)
        uc.append((R.cpu_seconds(eng.ps) - c1) * 1000)
    out[m] = {
        k: S.median(v)
        for k, v in (("load_ms", lw), ("unload_ms", uw), ("load_cpu", lc), ("unload_cpu", uc))
    }
R.terminate(eng.process)
a.out.mkdir(parents=True, exist_ok=True)
(a.out / "lifecycle.json").write_text(json.dumps(out))
shutil.rmtree(root, ignore_errors=True)
