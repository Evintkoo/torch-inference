# Copyright (c) 2026 Torviello.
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
    "base": f"{C}/torviello-engine-89114de5",
    "basecopy": f"{C}/torviello-engine-89114de5copy",
    "final": f"{C}/torviello-engine-a5dccea0",
}
P = "../evaluations/reports/2026-12-16-engine-iteration-2-proofs"
env = dict(os.environ, PYTHONPATH=".:contenders/_shared")
names = list(B)
for rnd in range(1, 9):
    k = (rnd - 1) % 3
    for n in names[k:] + names[:k]:
        out = f"{P}/lifecycle/{n}-{rnd}"
        if os.path.exists(f"{out}/lifecycle.json"):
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
                    "python",
                    f"{P}/lifecycle.py",
                    "--binary",
                    B[n],
                    "--out",
                    out,
                ],
                env=env,
            )
            if r.returncode == 0:
                break
            if r.returncode != 3:
                emit("FAILED", r.returncode, flush=True)
                sys.exit(r.returncode)
            emit("gate refused, wait 60s", flush=True)
            time.sleep(60)
emit("ALL DONE", flush=True)
