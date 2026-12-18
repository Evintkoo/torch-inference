# Copyright (c) 2026 Torviello.
"""Recheck for SLOWER rows (skill rule): the suspect rows alone, n=3000, 8 runs per binary in rotated order, with a
byte-identical copy of the old binary as the control. Each run writes results.json readable by compare interleaved.
Usage: recheck.py <binary-name> <out>; the host gate is the harness's own (never raised)."""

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



ROWS = {"E36", "E38", "E46", "E56", "E57", "E60", "E62"}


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
    meta = R.host_meta(a.binary, lib) | {
        "host_gate": host,
        "recheck_rows": sorted(ROWS | {"E72", "E73", "E74"}),
        "n": a.n,
    }
    root = Path(tempfile.mkdtemp(prefix="recheck-"))
    res = []
    eng = R.start_engine(a.binary, root / "main", lib, {})
    try:
        c = R.Http(eng.port)
        for m in R.ALL_MODELS:
            c.call("POST", f"/models/{m}/load", headers=eng.headers)
        for case in R.cases(a.n):
            if case.pid in ROWS:
                res.append(R.run_case(eng, case, 10))
        res += [r for r in R.ws_rows(eng, a.n) if r.process_id in {"E72", "E73", "E74"}]
    finally:
        R.terminate(eng.process)
    (a.out / "results.json").write_text(
        json.dumps({"meta": meta, "processes": [r.row() for r in res], "stages": []}, indent=2)
    )
    shutil.rmtree(root, ignore_errors=True)
    emit("wrote", a.out / "results.json", flush=True)
    return 0


raise SystemExit(main())
