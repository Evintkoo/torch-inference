# Copyright (c) 2026 Torviello.
"""Iteration 7, H1 to H3: old and new engine interleaved over HTTP, every cell behind the host gate.

usage: speed.py OLD NEW OUT.json [HOURS]  (run from torviello-bench/benchmarks; finished arms are kept)
"""

import json
import os
import random
import sys
import tempfile
import time
from pathlib import Path
from statistics import median

from benchlib import hostgate
from benchlib.contenders.base import Config
from benchlib.contenders.engine import Engine
from benchlib.loadgen import LoadSpec, run_load
from benchlib.workloads import BY_ID, request_for

W = BY_ID["w2-classify-resnet18"]
OLD, NEW, OUT = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
END = time.monotonic() + 3600 * float(sys.argv[4] if len(sys.argv) > 4 else 9)
# load1 <= 5 and CPU busy <= 40% as frozen in the plan; battery allowed by the owner on 2026-12-30.
GATE = hostgate.HostLimits(allow_battery=True)
ROUNDS, SECONDS = 5, 3
WIDE = {"TORCH_INFERENCE_PERMITS": "8", "TORCH_INTRA_THREADS": "0"}
TWO_CORES = {"TORCH_INFERENCE_PERMITS": "2"}
# name: (binary, variant, settings, client counts)
ARMS = {
    "coreml-old": (OLD, "coreml", WIDE, (1, 2, 4, 8)),
    "coreml-new": (NEW, "coreml", WIDE, (1, 2, 4, 8)),
    "cpu-old": (OLD, "onnx", WIDE, (1,)),
    "cpu-new": (NEW, "onnx", WIDE, (1,)),
    "cpu-2cores-1x2": (NEW, "onnx", TWO_CORES | {"TORCH_ONNX_SESSIONS": "1", "TORCH_INTRA_THREADS": "2"}, (1, 2)),
    "cpu-2cores-2x1": (NEW, "onnx", TWO_CORES | {"TORCH_ONNX_SESSIONS": "2", "TORCH_INTRA_THREADS": "1"}, (1, 2)),
}
PAIRS = {
    "H1 coreml": ("coreml-old", "coreml-new"),
    "H3 cpu": ("cpu-old", "cpu-new"),
    "H2 cpu 2 cores": ("cpu-2cores-1x2", "cpu-2cores-2x1"),
}


def quiet():
    while True:
        try:
            return hostgate.check(GATE)
        except hostgate.HostBusy as busy:
            if time.monotonic() > END:
                raise SystemExit(f"not settled, host stayed busy: {busy}") from busy
            time.sleep(10)


def measure(name):
    binary, variant, env, clients = ARMS[name]
    engine, rows = Engine(binary=binary, variant=variant, extra_env=env), []
    quiet()
    with tempfile.TemporaryDirectory() as directory:
        handle = engine.start(Path(directory), Config(2, 1), [W.model_id])
        try:
            request = request_for(W, 0)

            def load(count, seconds):
                url = handle.base_url + request.route
                return run_load(LoadSpec(url, request.body, request.content_type, count, 0, seconds))

            load(max(clients), 1)
            for count in clients:
                host = quiet()
                got = load(count, SECONDS)
                rows.append(
                    {"arm": name, "clients": count, "rps": got.rps, "p50_ms": got.p50_ms, "p99_ms": got.p99_ms,
                     "errors": got.errors, "load1": host["load1"], "busy": host["cpu_busy_pct"],
                     "power": host["power"], "load1_after": os.getloadavg()[0]}
                )
        finally:
            engine.stop(handle)
    return rows


def summary(rows):
    out = {}
    for label, (old, new) in PAIRS.items():
        for count in ARMS[new][3]:
            a, b = ([r["rps"] for r in rows if r["arm"] == arm and r["clients"] == count] for arm in (old, new))
            if a and b:
                out[f"{label} c={count}"] = {
                    "old": round(median(a), 1), "old_range": [round(min(a), 1), round(max(a), 1)],
                    "new": round(median(b), 1), "new_range": [round(min(b), 1), round(max(b), 1)],
                    "ratio": round(median(b) / median(a), 2), "runs": [len(a), len(b)],
                    "faster": min(b) > max(a), "slower": max(b) < min(a),
                }
    return out


rows = json.loads(OUT.read_text(encoding="utf-8"))["rows"] if OUT.exists() else []
rng = random.Random(91)  # noqa: S311 (run order, not a secret)
for index in range(ROUNDS):
    names = list(ARMS)
    rng.shuffle(names)
    for name in names:
        if any(r["round"] == index and r["arm"] == name for r in rows):
            continue
        rows += [{"round": index, **row} for row in measure(name)]
        OUT.write_text(json.dumps({"rows": rows, "summary": summary(rows)}, indent=1), encoding="utf-8")
        sys.stdout.write(f"{time.strftime('%H:%M')} round {index} {name}\n")
        sys.stdout.flush()
sys.stdout.write(json.dumps(summary(rows), indent=1) + "\n")
