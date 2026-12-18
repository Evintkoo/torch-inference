# Copyright (c) 2026 Torviello.
"""Six rotated process-evaluation runs, old = iteration 2 final (a5dccea0), new = iteration 3 fix 1; waits out host-gate refusals (exit 3), never raises a limit.
Layout after/old-N, after/new-N is the one compare_charts and compare_report read."""

import datetime
import os
import subprocess
import sys
import time


def emit(*parts: object, flush: bool = False) -> None:
    """CLI output: one line on stdout (a recorded driver script, not a service)."""
    sys.stdout.write(" ".join(str(part) for part in parts) + "\n")
    if flush:
        sys.stdout.flush()



C = os.path.expanduser("~/.cache/torviello/candidate")
B = {"old": f"{C}/torviello-engine-a5dccea0", "new": f"{C}/torviello-engine-fix1"}
P = "../evaluations/reports/2026-12-17-iteration-3-vs-iteration-2-proofs"
BUILD = "cargo build --release --locked --no-default-features --features torchscript -j 2"
env = dict(os.environ, PYTHONPATH=".:contenders/_shared")


def log(m):
    emit(datetime.datetime.now().strftime("%H:%M:%S"), m, flush=True)


for i in range(1, 7):
    for n in ("old", "new") if i % 2 else ("new", "old"):
        out = f"{P}/after/{n}-{i}"
        if os.path.exists(f"{out}/results.json"):
            continue
        while True:
            log(f"start {out}")
            r = subprocess.run(
                [
                    "uv",
                    "run",
                    "-q",
                    "--project",
                    "contenders/_shared",
                    "--with",
                    "psutil",
                    "--with",
                    "websockets",
                    "--with",
                    "openpyxl",
                    "--with",
                    "matplotlib",
                    "python",
                    "-m",
                    "benchlib.process_eval.run",
                    "--binary",
                    B[n],
                    "--out",
                    out,
                    "--build",
                    BUILD,
                ],
                env=env,
            )
            if r.returncode == 0:
                log(f"done {out}")
                break
            subprocess.run(["rm", "-rf", out])
            if r.returncode != 3:
                log(f"FAILED rc={r.returncode}")
                sys.exit(r.returncode)
            log("gate refused, wait 60s")
            time.sleep(60)
log("ALL DONE")
