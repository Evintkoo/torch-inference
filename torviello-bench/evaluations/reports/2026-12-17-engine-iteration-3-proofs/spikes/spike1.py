# Copyright (c) 2026 Torviello.
"""Spike 1 (iteration 3): are E50 E51 E52 E60 E61 E63 slower at all? The six rows alone, n=3000 without debug logging
(processes) and n=1000 with debug logging (stages); results.json is readable by `compare interleaved`.
Usage: spike1.py --binary B --out DIR. The host gate is the harness's own and is never raised."""

import argparse
import json
import shutil
import sys
import tempfile
from pathlib import Path

from benchlib.process_eval import run as R


def emit(*parts: object, flush: bool = False) -> None:
    """CLI output: one line on stdout (a recorded driver script, not a service)."""
    sys.stdout.write(" ".join(str(part) for part in parts) + "\n")
    if flush:
        sys.stdout.flush()



ROWS = {"E50", "E51", "E52", "E60", "E61", "E63"}


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--binary", type=Path)
    ap.add_argument("--out", type=Path)
    ap.add_argument("-n", type=int, default=3000)
    R.add_gate_args(ap)
    a = ap.parse_args()
    host = R.gate(a)
    if host is None:
        return 3
    a.binary = a.binary.resolve()
    a.out.mkdir(parents=True, exist_ok=True)
    lib = str(Path.home() / ".cache/torviello/libtorch/torch/lib")
    meta = R.host_meta(a.binary, lib) | {"host_gate": host, "rows": sorted(ROWS), "n": a.n}
    root = Path(tempfile.mkdtemp(prefix="spike1-"))
    res = []
    eng = R.start_engine(a.binary, root / "main", lib, {})
    try:
        c = R.Http(eng.port)
        for m in R.ALL_MODELS:
            c.call("POST", f"/models/{m}/load", headers=eng.headers)
        for case in R.cases(a.n):
            if case.pid in ROWS:
                res.append(R.run_case(eng, case, 20))
    finally:
        R.terminate(eng.process)
    stages = [s for s in R.stage_rows(a.binary, root, lib, 1000, 20) if s["eval_id"] in ROWS]
    (a.out / "results.json").write_text(
        json.dumps({"meta": meta, "processes": [r.row() for r in res], "stages": stages}, indent=2)
    )
    shutil.rmtree(root, ignore_errors=True)
    emit("wrote", a.out / "results.json", flush=True)
    return 0


raise SystemExit(main())
