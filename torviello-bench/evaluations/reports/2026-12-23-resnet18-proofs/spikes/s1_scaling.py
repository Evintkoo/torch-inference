# Copyright (c) 2026 Torviello.
"""S1: rps, latency and server CPU cores at 1 and 2 clients, configs interleaved over rounds."""

import os
import random
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from common import MAIN_BENCH, append, gate, log

os.environ.update(UV_OFFLINE="1", UV_NO_SYNC="1", PYTHONDONTWRITEBYTECODE="1")

from benchlib.contenders import fastapi_server, litserve_server  # noqa: E402
from benchlib.contenders.base import Config, descendants  # noqa: E402
from benchlib.contenders.engine import Engine  # noqa: E402
from benchlib.loadgen import LoadSpec, run_load  # noqa: E402
from benchlib.workloads import BY_ID, request_for  # noqa: E402

BINARY = Path.home() / ".cache/torviello/candidate/torviello-engine-fix1"
W = BY_ID["w2-classify-resnet18"]


def engine(permits, threads, adaptive):
    """extra_env is applied last, so this can also go past the 2-core budget (diagnostic)."""
    env = {
        "TORCH_INFERENCE_PERMITS": str(permits),
        "TORCH_INTRA_THREADS": str(threads),
        "TORCH_ADAPTIVE_THREADS": "true" if adaptive else "false",
    }
    return Engine(binary=BINARY, extra_env=env), Config(1, 1), None


def rival(module, cls, *args):
    venv = MAIN_BENCH / "contenders" / f"{module.PROJECT.name}" / ".venv"
    return cls(*args), Config(2, 1), str(venv)


ARMS = {
    "engine 2x2 adaptive (tuned)": lambda: engine(2, 2, True),
    "engine 2x1": lambda: engine(2, 1, False),
    "engine 1x2": lambda: engine(1, 2, False),
    "engine 1x1": lambda: engine(1, 1, False),
    "engine 2x2 fixed (4 threads, over budget)": lambda: engine(2, 2, False),
    "fastapi-torch 2x1": lambda: rival(fastapi_server, fastapi_server.FastApiServer, "torch"),
    "litserve 2x1": lambda: rival(litserve_server, litserve_server.LitServe),
}


def cpu_seconds(root):
    pids = ",".join(map(str, descendants(root)))
    out = subprocess.run(["/bin/ps", "-o", "time=", "-p", pids], capture_output=True, text=True)
    total = 0.0
    for text in out.stdout.split():
        seconds = 0.0
        for part in text.replace("-", ":").split(":"):
            seconds = seconds * 60 + float(part)
        total += seconds
    return total


def measure(handle, contender, clients, seconds):
    request = request_for(W, 0)
    path = getattr(contender, "path_for", lambda r: r)(request.route)
    spec = LoadSpec(
        handle.base_url + path, request.body, request.content_type, clients, 0, seconds,
        headers=dict(handle.headers),
    )
    run_load(LoadSpec(**{**spec.__dict__, "measure_s": 2}))
    before, started = cpu_seconds(handle.process.pid), time.monotonic()
    result = run_load(spec)
    cores = (cpu_seconds(handle.process.pid) - before) / (time.monotonic() - started)
    return result, cores


def main(rounds):
    rng = random.Random(87)  # noqa: S311
    for index in range(rounds):
        names = list(ARMS)
        rng.shuffle(names)
        for name in names:
            host = gate()
            contender, config, venv = ARMS[name]()
            if venv:
                os.environ["UV_PROJECT_ENVIRONMENT"] = venv
            with tempfile.TemporaryDirectory() as directory:
                handle = contender.start(Path(directory), config, [W.model_id])
                try:
                    for clients in rng.sample([1, 2], 2):
                        host = gate()
                        r, cores = measure(handle, contender, clients, 8)
                        row = {
                            "round": index, "arm": name, "clients": clients,
                            "rps": round(r.rps, 1), "p50_ms": round(r.p50_ms, 2),
                            "p99_ms": round(r.p99_ms, 2), "errors": r.errors,
                            "server_cores": round(cores, 2), "load1": host["load1"],
                            "busy": host["cpu_busy_pct"], "load1_after": os.getloadavg()[0],
                            "power": host["power"],
                        }
                        append("s1-scaling.jsonl", row)
                        log(row)
                finally:
                    contender.stop(handle)


if __name__ == "__main__":
    # the rival servers import their pipelines from the main checkout (model files live there)
    for module in (fastapi_server, litserve_server):
        module.SHARED = MAIN_BENCH / "contenders" / "_shared"
        module.PROJECT = MAIN_BENCH / "contenders" / module.PROJECT.name
    main(int(sys.argv[1]) if len(sys.argv) > 1 else 3)
