# Copyright (c) 2026 Torviello.
"""Checks every contender must pass; one helper so each contender's test file stays small."""

from benchlib import client, verify
from benchlib.workloads import request_for
from pipelines.routes import dispatch
from pipelines.runtime import TorchRuntime

SAMPLES = 4
GOLDEN_RUNTIME = TorchRuntime(1)


def assert_matches_golden(contender, handle, workload) -> None:
    """The first SAMPLES corpus requests of `workload` answer like the golden pipeline output."""
    for index in range(SAMPLES):
        request = request_for(workload, index)
        status, payload, content_type = dispatch(
            request.route, request.body, request.content_type, GOLDEN_RUNTIME
        )
        path = getattr(contender, "path_for", lambda route: route)(request.route)
        got_status, got_body, got_type = client.post(
            handle.port, path, request.body, request.content_type
        )
        verdict = verify.compare(status, payload, got_status, got_body, content_type or got_type)
        assert verdict.ok, f"{contender.id} {workload.id} #{index}: {verdict.reason}"
