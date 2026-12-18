# Copyright (c) 2026 Torviello.
"""Spike 2: where does the engine's CPU go on E50 (POST /classify demo 32x32) outside the logged stages? Loads the engine,
drives E50 for 25 s and samples the engine with macOS `sample` (call-tree by symbol). Usage: spike2_sample.py BIN OUT."""

import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

from benchlib.process_eval import run as R


def emit(*parts: object, flush: bool = False) -> None:
    """CLI output: one line on stdout (a recorded driver script, not a service)."""
    sys.stdout.write(" ".join(str(part) for part in parts) + "\n")
    if flush:
        sys.stdout.flush()



binary, out = Path(sys.argv[1]), Path(sys.argv[2])
out.parent.mkdir(parents=True, exist_ok=True)
lib = str(Path.home() / ".cache/torviello/libtorch/torch/lib")
root = Path(tempfile.mkdtemp(prefix="spike2-"))
eng = R.start_engine(binary, root / "e", lib, {})
c = R.Http(eng.port)
for m in R.ALL_MODELS:
    c.call("POST", f"/models/{m}/load", headers=eng.headers)
case = next(x for x in R.cases(100) if x.pid == "E50")
stop = False
n = 0


def drive():
    global n
    cl = R.Http(eng.port)
    while not stop:
        R.run_case_once(eng, cl, case)
        n += 1


t = threading.Thread(target=drive)
t.start()
time.sleep(2)
subprocess.run(["sample", str(eng.process.pid), "20", "-file", str(out)], check=False)
stop = True
t.join()
R.terminate(eng.process)
emit("requests", n)
