# Copyright (c) 2026 Torviello.
"""H4 on a settled asset: reload bench-resnet18 60 times after the asset is older than the 2 s settle rule.
The E16 row loads a fresh copy inside 2 s, where reuse is excluded by design (proof-log 03:3x).
Writes reload.json {load_ms, cpu_ms}. Host gate is the harness's own (exit 3 when refused)."""

import argparse
import json
import shutil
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
root = Path(tempfile.mkdtemp(prefix="reload-"))
eng = R.start_engine(a.binary.resolve(), root / "main", lib, {})
c = R.Http(eng.port)
time.sleep(3)
H = eng.headers
wall, cpu = [], []
c.call("POST", "/models/bench-resnet18/load", headers=H)
c.call("POST", "/models/bench-resnet18/unload", headers=H)
for _ in range(60):
    c0 = R.cpu_seconds(eng.ps)
    t = time.perf_counter()
    s, _ = c.call("POST", "/models/bench-resnet18/load", headers=H)
    assert s == 202, s
    wall.append((time.perf_counter() - t) * 1000)
    cpu.append((R.cpu_seconds(eng.ps) - c0) * 1000)
    c.call("POST", "/models/bench-resnet18/unload", headers=H)
R.terminate(eng.process)
a.out.mkdir(parents=True, exist_ok=True)
(a.out / "reload.json").write_text(
    json.dumps({"binary": str(a.binary), "load_ms": wall, "cpu_ms": cpu})
)
shutil.rmtree(root, ignore_errors=True)
