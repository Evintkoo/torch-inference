# Copyright (c) 2026 Torviello.
"""T-LOAD-*: the load driver against a real local HTTP server."""

import http.server
import threading

import pytest
from benchlib.loadgen import GeneratorSaturated, LoadSpec, parse_oha, run_load


class _Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    # Headers and body go out as two writes; with Nagle on, Linux delayed ACKs
    # hold the body ~40 ms and cap 4 connections near 100 req/s.
    disable_nagle_algorithm = True

    def do_POST(self) -> None:  # noqa: N802
        length = int(self.headers.get("content-length", 0))
        self.rfile.read(length)
        body = b'{"ok":true}'
        self.send_response(200)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *args: object) -> None:
        pass


@pytest.fixture()
def server():
    httpd = http.server.ThreadingHTTPServer(("127.0.0.1", 0), _Handler)
    thread = threading.Thread(target=httpd.serve_forever, daemon=True)
    thread.start()
    yield f"http://127.0.0.1:{httpd.server_address[1]}/classify"
    httpd.shutdown()


def test_parse_oha_reads_the_real_json_shape() -> None:
    sample = {
        "summary": {"requestsPerSec": 1000.5, "total": 2.0, "successRate": 1.0},
        "latencyPercentiles": {"p50": 0.001, "p95": 0.002, "p99": 0.004},
        "statusCodeDistribution": {"200": 2000},
        "errorDistribution": {},
    }
    result = parse_oha(sample)
    assert result.rps == pytest.approx(1000.5)
    assert (result.p50_ms, result.p95_ms, result.p99_ms) == (1.0, 2.0, 4.0)
    assert result.errors == 0 and result.ok == 2000


def test_run_load_counts_server_side_requests(server: str) -> None:
    spec = LoadSpec(
        url=server,
        body=b"x" * 64,
        content_type="application/octet-stream",
        concurrency=4,
        warmup_s=1,
        measure_s=2,
    )
    result = run_load(spec)
    assert result.errors == 0
    assert result.rps > 100
    assert 0.0 < result.generator_busy <= 1.0


def test_a_one_thread_generator_against_a_fast_server_is_flagged_f2(server: str) -> None:
    spec = LoadSpec(
        url=server,
        body=b"x",
        content_type="text/plain",
        concurrency=32,
        warmup_s=0,
        measure_s=2,
        generator_threads=1,
    )
    with pytest.raises(GeneratorSaturated) as raised:
        run_load(spec, max_busy=0.0001)
    assert "generator" in str(raised.value)
