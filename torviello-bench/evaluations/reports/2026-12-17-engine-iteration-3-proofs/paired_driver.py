# Copyright (c) 2026 Torviello.
"""Runs `paired` and waits out gate refusals (exit 3); never raises a limit. Usage: paired_driver.py <name> <a> <b> [--b-env K=V]"""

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
BIN = {
    "base": f"{C}/torviello-engine-89114de5",
    "copy": f"{C}/torviello-engine-89114de5copy",
    "final": f"{C}/torviello-engine-a5dccea0",
    "fix1": f"{C}/torviello-engine-fix1",
}
name, a, b, *extra = sys.argv[1:]
P = "../evaluations/reports/2026-12-17-engine-iteration-3-proofs"
out = f"{P}/paired/{name}"
env = dict(os.environ, PYTHONPATH=".:contenders/_shared")
while True:
    emit(datetime.datetime.now().strftime("%H:%M:%S"), "start", name, flush=True)
    r = subprocess.run(
        [
            "nice",
            "-n",
            "10",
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
            "-m",
            "benchlib.process_eval.paired",
            "--a",
            BIN[a],
            "--b",
            BIN[b],
            "--out",
            out,
            *extra,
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
emit("DONE", name, flush=True)
