# Copyright (c) 2026 Torviello.
"""Spike 1 driver: 8 rounds x (old, copy, new), start rotated each round; waits out gate refusals (exit 3), never raises a limit."""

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
B = {
    "old": f"{C}/torviello-engine-89114de5",
    "copy": f"{C}/torviello-engine-89114de5copy",
    "new": f"{C}/torviello-engine-a5dccea0",
}
P = "../evaluations/reports/2026-12-17-engine-iteration-3-proofs/spikes"
env = dict(os.environ, PYTHONPATH=".:contenders/_shared")
names = list(B)
for rnd in range(1, 9):
    k = (rnd - 1) % 3
    for n in names[k:] + names[:k]:
        out = f"{P}/spike1/{n}-{rnd}"
        if os.path.exists(f"{out}/results.json"):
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
                    f"{P}/spike1.py",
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
