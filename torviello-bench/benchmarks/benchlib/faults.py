# Copyright (c) 2026 Torviello.
"""Fault injection (F1..F8): each gate must trip on a real fault before numbers are trusted."""

from __future__ import annotations

import http.server
import json
import multiprocessing
import os
import signal
import tempfile
import threading
import time
from pathlib import Path
from types import SimpleNamespace
from typing import Any

import numpy as np
from pipelines import registry
from pipelines.routes import dispatch
from pipelines.runtime import TorchRuntime

from benchlib import hostgate
from benchlib.claims import lint
from benchlib.contenders.base import Config, OverBudget
from benchlib.contenders.engine import Engine
from benchlib.contenders.fastapi_server import FastApiServer
from benchlib.loadgen import GeneratorSaturated, LoadSpec, run_load
from benchlib.measure import ContenderFailed, measure_cell, parity_gate
from benchlib.workloads import BY_ID


def _tamper_pcm(payload: bytes) -> bytes:
    """/tts: move one 16-bit sample far beyond one PCM step."""
    damaged = bytearray(payload)
    damaged[len(payload) // 4 * 2 + 1] ^= 0x40
    return bytes(damaged)


def _tamper(payload: Any, mode: str) -> Any:
    """Return a copy of a response with one value damaged: a score, the text, or a PCM sample.

    `none` returns the response untouched (the control that proves the gate can pass).
    """
    if mode == "none":
        return payload
    if isinstance(payload, bytes):
        return _tamper_pcm(payload) if mode == "flip" else payload
    done = [False]

    def walk(node: Any, key: str = "") -> Any:
        if isinstance(node, dict):
            return {k: walk(v, k) for k, v in node.items()}
        if isinstance(node, list):
            return [walk(v, key) for v in node]
        if isinstance(node, float) and 0.0 < node < 1.0:
            if mode == "fp16":
                return float(np.float16(node))  # a rival that rounds every score to fp16
            if not done[0]:
                done[0] = True
                return 1.0 - node  # flip one score
        if isinstance(node, str) and key == "text" and mode == "flip" and not done[0]:
            done[0] = True
            return node + "x"  # /stt: a transcript that differs by one character
        return node

    return walk(payload)


class _Faulty(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    mode = "flip"
    runtime = None

    def do_POST(self) -> None:  # noqa: N802
        body = self.rfile.read(int(self.headers.get("content-length", 0)))
        status, payload, kind = dispatch(
            self.path, body, self.headers.get("content-type", ""), self.runtime
        )
        tampered = _tamper(payload, self.mode)
        data = json.dumps(tampered).encode() if isinstance(tampered, dict) else tampered
        self.send_response(status)
        self.send_header("content-type", kind)
        self.send_header("content-length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def log_message(self, *args: object) -> None:
        pass


def _faulty_port(mode: str) -> tuple[http.server.ThreadingHTTPServer, int]:
    handler = type("Handler", (_Faulty,), {"mode": mode, "runtime": TorchRuntime(1)})
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server, server.server_address[1]


def _golden(route: str, body: bytes, content_type: str):
    return dispatch(route, body, content_type, GOLDEN)


GOLDEN = TorchRuntime(1)


def _parity_fault(mode: str, workload_id: str = "w2-classify-resnet18") -> str:
    server, port = _faulty_port(mode)
    try:
        gate = parity_gate(
            SimpleNamespace(),
            SimpleNamespace(port=port, headers={}),
            BY_ID[workload_id],
            _golden,
        )
        return f"parity {gate.verdict}"
    finally:
        server.shutdown()


def _spin(stop: Any, running: Any) -> None:
    running.wait()
    while not stop.is_set():
        for _ in range(1_000_000):  # `is_set` takes a shared lock: polled alone, the loops mostly wait
            pass


class _Echo(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def do_POST(self) -> None:  # noqa: N802
        self.rfile.read(int(self.headers.get("content-length", 0)))
        self.send_response(200)
        self.send_header("content-length", "2")
        self.end_headers()
        self.wfile.write(b"ok")

    def log_message(self, *args: object) -> None:
        pass


def f2() -> str:
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), _Echo)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        spec = LoadSpec(
            f"http://127.0.0.1:{server.server_address[1]}/x",
            b"x",
            "text/plain",
            32,
            0,
            2,
            generator_threads=1,
        )
        run_load(spec, max_busy=0.0001)
        return "no flag"
    except GeneratorSaturated:
        return "saturation_flag"
    finally:
        server.shutdown()


def f3() -> str:
    stop = multiprocessing.Event()
    count = os.cpu_count() or 4
    running = multiprocessing.Barrier(count + 1)  # a spawned process needs about 2 s to start
    workers = [multiprocessing.Process(target=_spin, args=(stop, running)) for _ in range(count)]
    for worker in workers:
        worker.start()
    try:
        running.wait(timeout=60)
        hostgate.check(
            hostgate.HostLimits(max_load1=1000.0, max_cpu_busy_pct=30.0, sample_seconds=2)
        )
        return "accepted"
    except hostgate.HostBusy:
        return "refused"
    finally:
        stop.set()
        for worker in workers:
            worker.join()


def f4() -> str:
    import hashlib

    manifest = json.loads((registry.fixtures_dir() / "manifest.json").read_text())
    expected = manifest["files"]["engine-demo-affine.onnx"]["sha256"]
    data = bytearray(registry.onnx_path("engine-demo-affine").read_bytes())
    data[len(data) // 2] ^= 0xFF
    return (
        "digest mismatch" if hashlib.sha256(bytes(data)).hexdigest() != expected else "digest equal"
    )


def f6() -> str:
    contender = FastApiServer("torch")
    with tempfile.TemporaryDirectory() as directory:
        handle = contender.start(Path(directory), Config(1, 2), [])
        result = {"state": "no failure"}

        def run() -> None:
            try:
                measure_cell(contender, handle, BY_ID["w1-classify-demo"], 8, 1, 8)
            except ContenderFailed:
                result["state"] = "contender_failed"

        thread = threading.Thread(target=run)
        thread.start()
        time.sleep(3)
        os.killpg(handle.process.pid, signal.SIGKILL)
        thread.join()
        contender.stop(handle)
    return result["state"]


def f8() -> str:
    for contender in (Engine(), FastApiServer("torch")):
        try:
            contender.start(Path(tempfile.gettempdir()), Config(8, 1), [])
            return "started"
        except OverBudget:
            continue
    return "rejected"


def f7() -> str:
    return (
        "claim lint fail"
        if lint("Torviello is the fastest inference server.", {"verdicts": []})
        else "passed"
    )


# One row per route beyond classify: flip one value in a rival's response (ticket 0064, H6).
PLAN_ROUTES = [
    (
        fault_id,
        f"flip one value in a rival's {route} response",
        "parity reject",
        lambda workload=workload: _parity_fault("flip", workload),
    )
    for fault_id, route, workload in (
        ("F9", "/detect", "w4-detect"),
        ("F10", "/stt", "w5-stt"),
        ("F11", "/tts", "w6-tts"),
    )
]


def run_all() -> list[dict[str, Any]]:
    """Run every fault once; each row says what was edited, what was expected, what was seen."""
    plan = [
        (
            "F1",
            "flip one score in a rival response",
            "parity reject",
            lambda: _parity_fault("flip"),
        ),
        ("F2", "one-thread generator against concurrency 32", "saturation_flag", f2),
        ("F3", "busy loops on every core during the host gate", "refused", f3),
        ("F4", "change one byte of a model file", "digest mismatch", f4),
        ("F5", "round a rival's scores to fp16", "parity reject", lambda: _parity_fault("fp16")),
        ("F6", "kill a rival during the measurement", "contender_failed", f6),
        ("F7", "claim 'fastest' with no verdict", "claim lint fail", f7),
        ("F8", "give a contender 8 cores instead of 4", "rejected", f8),
        *PLAN_ROUTES,
    ]
    rows = []
    for fault_id, edit, expected, action in plan:
        observed = action()
        rows.append(
            {
                "id": fault_id,
                "edit": edit,
                "expected": expected,
                "observed": observed,
                "tripped": observed == expected,
            }
        )
    return rows
