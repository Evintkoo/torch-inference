# Copyright (c) 2026 Torviello.
"""C4 LitServe: a real server, the shared parity, stop, budget and kill checks (T-CON-*, F6, F8)."""

import os
import signal

import pytest
import suite
from benchlib import client, verify
from benchlib.contenders.base import Config, OverBudget, descendants, listener_free
from benchlib.contenders.litserve_server import LitServe
from benchlib.workloads import WORKLOADS, request_for
from pipelines.registry import ALL_MODELS
from pipelines.routes import dispatch


@pytest.fixture(scope="module")
def served(tmp_path_factory):
    contender = LitServe()
    handle = contender.start(
        tmp_path_factory.mktemp("litserve"), Config(workers=1, threads=2), list(ALL_MODELS)
    )
    yield contender, handle
    contender.stop(handle)


@pytest.mark.parametrize("workload", WORKLOADS, ids=lambda workload: workload.id)
def test_every_workload_matches_the_golden_output(served, workload) -> None:
    contender, handle = served
    for index in range(suite.SAMPLES):
        request = request_for(workload, index)
        status, payload, content_type = dispatch(
            request.route, request.body, request.content_type, suite.GOLDEN_RUNTIME
        )
        got = client.post(
            handle.port, contender.path_for(request.route), request.body, request.content_type
        )
        verdict = verify.compare(status, payload, got[0], got[1], content_type or got[2])
        assert verdict.ok, f"{workload.id} #{index}: {verdict.reason}"


def test_fifty_sequential_classify_requests_succeed(served) -> None:
    contender, handle = served
    workload = WORKLOADS[0]
    for index in range(50):
        request = request_for(workload, index)
        status, _body, _type = client.post(
            handle.port, contender.path_for(request.route), request.body, request.content_type
        )
        assert status == 200, f"request {index} answered {status}"


def test_a_refused_request_keeps_its_status(served) -> None:
    contender, handle = served
    status, body, content_type = client.post(
        handle.port, contender.path_for("/infer"), b"not json", "application/json"
    )
    assert status in (400, 415, 422), (status, body)
    assert "json" in content_type


def test_stop_leaves_no_listener_and_no_children(tmp_path) -> None:
    contender = LitServe()
    handle = contender.start(tmp_path, Config(workers=2, threads=1), [])
    pids = descendants(handle.process.pid)
    assert len(pids) >= 3  # uv, the LitServe parent, its API server and its workers
    contender.stop(handle)
    assert listener_free(handle.port)
    for pid in pids:
        with pytest.raises(ProcessLookupError):
            os.kill(pid, 0)


def test_f8_a_config_over_the_budget_is_refused(tmp_path) -> None:
    with pytest.raises(OverBudget):
        LitServe().start(tmp_path, Config(workers=4, threads=2), [])


def test_f6_a_killed_server_is_visible_to_the_caller(tmp_path) -> None:
    contender = LitServe()
    handle = contender.start(tmp_path, Config(workers=1, threads=1), [])
    os.killpg(handle.process.pid, signal.SIGKILL)
    handle.process.wait(10)
    with pytest.raises(OSError):
        client.post(handle.port, "/infer", b"{}", "application/json", timeout=3)
    contender.stop(handle)
