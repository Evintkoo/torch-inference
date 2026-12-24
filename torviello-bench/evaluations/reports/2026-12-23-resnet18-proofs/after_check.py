# Copyright (c) 2026 Torviello.
"""H2 parity through the HTTP API, H5 cached reload, and the stage split of the CoreML engine.

usage: after_check.py NEW_BINARY OLD_BINARY  (run from torviello-bench/benchmarks)
"""

import http.client
import json
import math
import os
import sys
import tempfile
import time
from pathlib import Path
from statistics import median

from benchlib.contenders.base import Config
from benchlib.contenders.engine import Engine
from benchlib.loadgen import LoadSpec, run_load
from benchlib.workloads import BY_ID, request_for
from pipelines import corpus


def emit(*parts):
    sys.stdout.write(" ".join(map(str, parts)) + "\n")
    sys.stdout.flush()


W = BY_ID["w2-classify-resnet18"]
LIMIT = 1e-2  # T_PARITY_FP16
requests = [request_for(W, i) for i in range(corpus.COUNT)]


def post(port, path, body=b"", kind="application/json", method="POST"):
    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=60)
    connection.request(method, path, body, {"Content-Type": kind})
    response = connection.getresponse()
    data = response.read()
    connection.close()
    return response.status, data


def answers(port):
    out = []
    for r in requests:
        status, data = post(port, r.route, r.body, r.content_type)
        assert status == 200, (status, data[:200])
        out.append(json.loads(data)["data"][0]["predictions"])
    return out


def compare(new, old):
    same_top = sum(a[0]["label"] == b[0]["label"] for a, b in zip(new, old, strict=True))
    worst = 0.0
    for a, b in zip(new, old, strict=True):
        scores = {p["label"]: p["score"] for p in b}
        worst = max(
            [worst]
            + [abs(math.log(p["score"]) - math.log(scores[p["label"]])) for p in a if p["label"] in scores]
        )
    return same_top, worst


def stages(log):
    found = {}
    for line in log.read_text(errors="replace").splitlines():
        try:
            f = json.loads(line).get("fields", {})
        except ValueError:
            continue
        for key in ("run_us", "wait_us", "decode_us", "resize_us", "micros"):
            if key in f:
                found.setdefault(f"{f.get('event')}.{key}", []).append(f[key])
    return {k: (len(v), median(v)) for k, v in found.items()}


def main(new, old):
    os.environ["RUST_LOG"] = "info,torviello_engine=debug"
    got = {}
    for name, engine in (
        ("new", Engine(binary=new, variant="coreml", extra_env={"TORCH_PREPARE_SLOTS": "2"})),
        ("old", Engine(binary=old)),
    ):
        with tempfile.TemporaryDirectory() as directory:
            handle = engine.start(Path(directory), Config(2, 1), [W.model_id])
            try:
                got[name] = answers(handle.port)
                if name == "new":
                    reloads = []
                    for _ in range(10):
                        assert post(handle.port, f"/models/{W.model_id}/unload")[0] < 300
                        started = time.perf_counter()
                        status, data = post(handle.port, f"/models/{W.model_id}/load")
                        assert status == 202, (status, data)
                        reloads.append(time.perf_counter() - started)
                    emit("reload_s median", round(median(reloads), 3), "max", round(max(reloads), 3))
                    r = requests[0]
                    run_load(LoadSpec(handle.base_url + r.route, r.body, r.content_type, 1, 0, 3.0))
                    emit("stages", stages(handle.log_path if hasattr(handle, "log_path") else Path(directory) / "engine.log"))
            finally:
                engine.stop(handle)
    same, worst = compare(got["new"], got["old"])
    emit(f"parity: same top class {same}/{len(requests)}, worst log-score difference {worst:.6f}, limit {LIMIT}")
    assert same == len(requests) and worst <= LIMIT, "H2 falsified"


main(Path(sys.argv[1]).expanduser(), Path(sys.argv[2]).expanduser())
