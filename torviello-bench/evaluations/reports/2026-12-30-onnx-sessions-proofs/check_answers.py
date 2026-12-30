# Copyright (c) 2026 Torviello.
"""Iteration 7, H4 (same answers) and H5 (memory per session), through the HTTP API.

usage: check_answers.py OLD NEW OUT.json  (run from torviello-bench/benchmarks)
"""

import http.client
import json
import math
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from statistics import median

from benchlib.contenders.base import Config
from benchlib.contenders.engine import Engine
from benchlib.workloads import BY_ID, request_for
from pipelines import corpus

W = BY_ID["w2-classify-resnet18"]
REQUESTS = [request_for(W, i) for i in range(corpus.COUNT)]
OLD, NEW = Path(sys.argv[1]), Path(sys.argv[2])


def ask(port, request):
    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=60)
    connection.request("POST", request.route, request.body, {"Content-Type": request.content_type})
    response = connection.getresponse()
    data = response.read()
    connection.close()
    assert response.status == 200, (response.status, data[:200])
    return {p["label"]: p["score"] for p in json.loads(data)["data"][0]["predictions"]}


def footprint_mb(pid):
    text = subprocess.run(["footprint", str(pid)], capture_output=True, text=True, check=True).stdout
    size, unit = re.search(r"Footprint: ([\d.]+) (KB|MB|GB)", text).groups()
    return float(size) * {"KB": 1e-3, "MB": 1, "GB": 1e3}[unit]


def run(binary, variant, sessions, clients):
    env = {"TORCH_INFERENCE_PERMITS": "8", "TORCH_INTRA_THREADS": "1", "TORCH_ONNX_SESSIONS": str(sessions)}
    engine = Engine(binary=binary, variant=variant, extra_env=env)
    with tempfile.TemporaryDirectory() as directory:
        handle = engine.start(Path(directory), Config(2, 1), [W.model_id])
        try:
            with ThreadPoolExecutor(clients) as pool:
                answers = list(pool.map(lambda r: ask(handle.port, r), REQUESTS * 4))
            memory = footprint_mb(handle.process.pid)
            log = (Path(directory) / "engine.log").read_text(errors="replace")
        finally:
            engine.stop(handle)
    ready = re.search(r'"event":"onnx_sessions_ready".*', log)
    counted = re.search(r'"sessions":(\d+)', ready.group()) if ready else None
    return answers, memory, int(counted.group(1)) if counted else None


report = {}
for variant in ("onnx", "coreml"):
    base, _, _ = run(OLD, variant, 1, 1)
    memory = {1: [], 2: []}
    for _ in range(3):
        for sessions in (1, 2):
            got, used, counted = run(NEW, variant, sessions, 8)
            assert counted == sessions, (counted, sessions)
            memory[sessions].append(used)
            worst = max(
                abs(math.log(a[k]) - math.log(b[k])) if k in b else math.inf
                for a, b in zip(got, base, strict=True)
                for k in a
            )
            cell = report.setdefault(f"{variant}-{sessions}", {"answers": len(got), "equal": [], "worst_log_diff": []})
            cell["equal"].append(sum(a == b for a, b in zip(got, base, strict=True)))
            cell["worst_log_diff"].append(worst)
            cell["memory_mb"] = memory[sessions]
    report[f"{variant}-added_mb"] = median(memory[2]) - median(memory[1])
Path(sys.argv[3]).write_text(json.dumps(report, indent=1), encoding="utf-8")
sys.stdout.write(json.dumps(report, indent=1) + "\n")
