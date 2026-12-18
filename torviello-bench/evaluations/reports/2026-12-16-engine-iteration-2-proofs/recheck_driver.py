# Copyright (c) 2026 Torviello.
"""Runs recheck.py: 8 rounds x (old, copy, mid, new), start rotated each round. Waits out gate refusals (exit 3)."""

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



C = os.path.expanduser("~/.cache/torviello")
B = {
    "old": f"{C}/baseline/torviello-engine-ec57b66a",
    "copy": f"{C}/candidate/torviello-engine-oldcopy",
    "mid": f"{C}/candidate/torviello-engine-49df9ea1",
    "new": f"{C}/candidate/torviello-engine-89114de5",
}
P = "../evaluations/reports/2026-12-16-engine-iteration-2-proofs"
env = dict(os.environ, PYTHONPATH=".:contenders/_shared")
names = ["old", "copy", "mid", "new"]
for rnd in range(1, 9):
    k = (rnd - 1) % 4
    for n in names[k:] + names[:k]:
        out = f"{P}/recheck/{n}-{rnd}"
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
                    f"{P}/recheck.py",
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
