# Copyright (c) 2026 Torviello.
"""Competitive CPU benchmark driver (Task 5): runs the `just bench-compete` steps for the iteration 3 binary into
reports/2026-12-17-competitive-cpu; waits out the harness's own host gate (exit 3 or 4: rerun, every step resumes);
never raises a limit. Run from the repository root."""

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



REPORT = "2026-12-17-competitive-cpu"
LIB = os.path.expanduser("~/.cache/torviello/libtorch/torch")
env = dict(
    os.environ,
    LIBTORCH=LIB,
    DYLD_LIBRARY_PATH=f"{LIB}/lib",
    PYTHONPATH="torviello-bench/benchmarks:torviello-bench/benchmarks/contenders/_shared",
)


def log(m):
    emit(datetime.datetime.now().strftime("%H:%M:%S"), m, flush=True)


for step in ("manifest", "tune", "campaign", "runtimes", "soak", "faults", "report"):
    while True:
        log(f"start {step}")
        r = subprocess.run(
            [
                "nice",
                "-n",
                "10",
                "env",
                f"DYLD_LIBRARY_PATH={LIB}/lib",
                "uv",
                "run",
                "--project",
                "torviello-bench/benchmarks/contenders/_shared",
                "python",
                "-m",
                "benchlib.compete",
                "--report",
                REPORT,
                step,
            ],
            env=env,
            stderr=subprocess.PIPE,
            text=True,
        )
        tail = (r.stderr or "")[-3000:]
        sys.stderr.write(tail[-600:] + "\n")
        if r.returncode == 0:
            log(f"done {step}")
            break
        if r.returncode in (3, 4) or "HostBusy" in tail:
            log(f"host gate (rc {r.returncode}); wait 60s and resume")
            time.sleep(60)
            continue
        log(f"FAILED {step} rc={r.returncode}")
        sys.exit(r.returncode)
log("ALL DONE")
