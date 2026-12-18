# Copyright (c) 2026 Torviello.
"""The lane's live module: mode selection and the shed counter read from a real HTTP server.

The paths that start engines, rivals and `oha` need a quiet host and are not run here.
"""

import argparse
import http.server
import threading
from types import SimpleNamespace

from benchlib import lane, lane_live


def parse(*argv: str) -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    lane.add_parser(parser.add_subparsers())
    return parser.parse_args(["lane", *argv])


def test_every_lane_flag_selects_exactly_one_mode() -> None:
    assert lane_live.mode_of(parse()) == "lane"
    assert lane_live.mode_of(parse("--runs", "3", "--workloads", "w1")) == "lane"
    assert lane_live.mode_of(parse("--crosscheck")) == "crosscheck"
    assert lane_live.mode_of(parse("--control", "same")) == "control"
    assert lane_live.mode_of(parse("--control", "slowed")) == "control"
    assert lane_live.mode_of(parse("--slowed", "graded")) == "slowed"
    assert lane_live.mode_of(parse("--calibrate-graded")) == "calibrate"


class Metrics(http.server.BaseHTTPRequestHandler):
    def do_GET(self) -> None:  # noqa: N802
        body = b'inference_shed_total{route="/classify"} 2\ninference_shed_total{route="/x"} 5\n'
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_: object) -> None:
        return


def test_the_shed_counter_is_read_over_http() -> None:
    server = http.server.HTTPServer(("127.0.0.1", 0), Metrics)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        assert lane_live.shed_total(SimpleNamespace(port=server.server_port)) == 7
    finally:
        server.shutdown()
        server.server_close()
