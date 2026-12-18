# Copyright (c) 2026 Torviello.
"""Scaling sweeps for the iteration-2-vs-iteration-1 comparison: old = 89114de5, new = a5dccea0, alternated twice. Refused runs wait and rerun."""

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
B = {"old": f"{C}/torviello-engine-89114de5", "new": f"{C}/torviello-engine-a5dccea0"}
V = "../evaluations/reports/2026-12-17-iteration-2-vs-iteration-1-proofs"
env = dict(os.environ, PYTHONPATH=".:contenders/_shared")
for rnd in (1, 2):
    for n in ("old", "new"):
        out = f"{V}/after/scaling-{n}" if rnd == 1 else f"{V}/after/scaling-{n}-2"
        if os.path.exists(f"{out}/scaling.json"):
            continue
        while True:
            emit(datetime.datetime.now().strftime("%H:%M:%S"), "start", out, flush=True)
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
                    "benchlib.process_eval.scaling",
                    "--binary",
                    B[n],
                    "--out",
                    out,
                ],
                env=env,
            )
            if r.returncode == 0:
                break
            subprocess.run(["rm", "-rf", out])
            if r.returncode != 3:
                emit("FAILED", r.returncode, flush=True)
                sys.exit(r.returncode)
            emit("gate refused, wait 60s", flush=True)
            time.sleep(60)
emit("ALL DONE", flush=True)
