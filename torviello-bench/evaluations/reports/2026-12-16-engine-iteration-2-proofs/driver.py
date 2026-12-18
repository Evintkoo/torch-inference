# Copyright (c) 2026 Torviello.
"""Measurement driver for iteration 2: waits out host-gate refusals (exit 3) and reruns that run. Never raises a limit."""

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
    "final": f"{C}/candidate/torviello-engine-a5dccea0",
}
P = "../evaluations/reports/2026-12-16-engine-iteration-2-proofs"
BUILD = "cargo build --release --locked --no-default-features --features torchscript -j 2"
env = dict(os.environ, PYTHONPATH=".:contenders/_shared")


def log(m):
    emit(datetime.datetime.now().strftime("%H:%M:%S"), m, flush=True)


def step(mod, name, out, extra=()):
    if os.path.exists(f"{out}/results.json") or os.path.exists(f"{out}/scaling.json"):
        return
    cmd = [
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
        f"benchlib.process_eval.{mod}",
        "--binary",
        B[name],
        "--out",
        out,
        *extra,
    ]
    while True:
        log(f"start {mod} {name} -> {out}")
        r = subprocess.run(cmd, env=env, nice=0) if False else subprocess.run(cmd, env=env)
        if r.returncode == 0:
            log(f"done {out}")
            return
        if r.returncode == 3:
            log("gate refused, wait 60s")
            subprocess.run(["rm", "-rf", out])
            time.sleep(60)
            continue
        log(f"FAILED rc={r.returncode} {out}")
        sys.exit(r.returncode)


a = sys.argv[1]
if a == "h0":
    for i in (1, 2, 3):
        for n in ("old", "copy"):
            step("run", n, f"{P}/after-h0/{n}-{i}", ["--build", BUILD])
elif a == "h1":
    for i, order in enumerate(
        (("old", "mid", "new"), ("mid", "new", "old"), ("new", "old", "mid")), 1
    ):
        for n in order:
            step("run", n, f"{P}/after/{n}-{i}", ["--build", BUILD])
elif a == "scale":
    for i in (1, 2):
        for n in ("old", "new"):
            step("scaling", n, f"{P}/after/scaling-{n}-{i}")
elif a == "final":
    for b in (1, 2):
        for i, order in enumerate((("new", "final"), ("final", "new"), ("new", "final")), 1):
            for n in order:
                step("run", n, f"{P}/after-final/b{b}-{n}-{i}", ["--build", BUILD])
