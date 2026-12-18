"""Runs `paired` and waits out gate refusals (exit 3); never raises a limit. Usage: paired_driver.py <name> <a> <b> [--b-env K=V]"""

import datetime
import os
import subprocess
import sys
import time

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
    print(datetime.datetime.now().strftime("%H:%M:%S"), "start", name, flush=True)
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
        print("FAILED", r.returncode, flush=True)
        sys.exit(r.returncode)
    print("gate refused, wait 60s", flush=True)
    time.sleep(60)
print("DONE", name, flush=True)
