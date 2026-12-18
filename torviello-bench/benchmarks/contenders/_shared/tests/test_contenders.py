# Copyright (c) 2026 Torviello.
"""T-CON-*, T-BUDGET-1, F6, F8: every contender is a real server that matches the golden outputs."""

import json
import os
import signal

import pytest
import suite
from benchlib import client
from benchlib.contenders.base import Config, OverBudget, descendants, listener_free
from benchlib.contenders.engine import Engine
from benchlib.contenders.fastapi_server import FastApiServer
from benchlib.protocol import make_jwt
from benchlib.workloads import WORKLOADS
from pipelines.registry import ALL_MODELS

CONTENDERS = {
    "engine": Engine,
    "fastapi-torch": lambda: FastApiServer("torch"),
    "fastapi-ort": lambda: FastApiServer("ort"),
}


@pytest.fixture(scope="module", params=sorted(CONTENDERS))
def served(request, tmp_path_factory):
    contender = CONTENDERS[request.param]()
    handle = contender.start(
        tmp_path_factory.mktemp(request.param), Config(workers=1, threads=2), list(ALL_MODELS)
    )
    yield contender, handle
    contender.stop(handle)


@pytest.mark.parametrize("workload", WORKLOADS, ids=lambda workload: workload.id)
def test_every_workload_matches_the_golden_output(served, workload) -> None:
    contender, handle = served
    suite.assert_matches_golden(contender, handle, workload)


def test_stop_leaves_no_listener_and_no_children(tmp_path) -> None:
    contender = FastApiServer("torch")
    handle = contender.start(tmp_path, Config(workers=2, threads=1), [])
    pids = descendants(handle.process.pid)
    assert len(pids) >= 3  # uv, the uvicorn parent and its workers
    contender.stop(handle)
    assert listener_free(handle.port)
    for pid in pids:
        with pytest.raises(ProcessLookupError):
            os.kill(pid, 0)


def test_f8_a_config_over_the_budget_is_refused(tmp_path) -> None:
    for contender in (Engine(), FastApiServer("torch")):
        with pytest.raises(OverBudget):
            contender.start(tmp_path, Config(workers=4, threads=2), [])


def test_f6_a_killed_server_is_visible_to_the_caller(tmp_path) -> None:
    contender = FastApiServer("torch")
    handle = contender.start(tmp_path, Config(workers=1, threads=1), [])
    os.killpg(handle.process.pid, signal.SIGKILL)
    handle.process.wait(10)
    with pytest.raises(OSError):
        client.post(handle.port, "/infer", b"{}", "application/json", timeout=3)
    contender.stop(handle)


def _golden(route, body, content_type):
    return suite.dispatch(route, body, content_type, suite.GOLDEN_RUNTIME)


def test_engine_auth_row_passes_parity_and_load(tmp_path) -> None:
    """T-AUTH-1: the login-checked engine row sends its token in the parity gate and the load."""
    from benchlib.measure import measure_cell, parity_gate
    from benchlib.workloads import BY_ID

    workload = BY_ID["w3-infer-affine"]
    contender = Engine(auth=True)
    handle = contender.start(tmp_path, Config(workers=1, threads=1), list(ALL_MODELS))
    try:
        assert parity_gate(contender, handle, workload, _golden).verdict == "pass"
        row = measure_cell(contender, handle, workload, 1, 1, 1)
        assert row["errors"] == 0 and row["rps"] > 0
        assert "Bearer" not in json.dumps(row)
        token = handle.headers["Authorization"].split(" ", 1)[1]
        assert token not in handle.log_path.read_text(errors="ignore")
        assert token not in json.dumps(row)
    finally:
        contender.stop(handle)


def test_f3_a_request_without_the_token_is_refused_by_the_auth_row(tmp_path) -> None:
    """F3: the auth row checks tokens, so the earlier 100% failure was the client's omission."""
    from benchlib.workloads import BY_ID, request_for

    workload = BY_ID["w3-infer-affine"]
    contender = Engine(auth=True)
    handle = contender.start(tmp_path, Config(workers=1, threads=1), list(ALL_MODELS))
    try:
        request = request_for(workload, 0)
        status, _, _ = client.post(handle.port, request.route, request.body, request.content_type)
        assert status == 401
        other_secret = "another-secret-0123456789-abcdefghijklmnop"  # noqa: S105
        wrong = {"Authorization": "Bearer " + make_jwt(other_secret)}
        status, _, _ = client.post(
            handle.port, request.route, request.body, request.content_type, headers=wrong
        )
        assert status == 401
    finally:
        contender.stop(handle)
