# Copyright (c) 2026 Torviello.
"""C5 BentoML: T-CON-*, T-BUDGET-1, F6, F8 against a real `bentoml serve`."""

import os
import signal
import time

import pytest
from benchlib import client, verify
from benchlib.contenders.base import Config, OverBudget, descendants, listener_free
from benchlib.contenders.bentoml_server import Bento
from benchlib.workloads import WORKLOADS, request_for
from pipelines.registry import ALL_MODELS
from pipelines.routes import dispatch
from pipelines.runtime import TorchRuntime

GOLDEN = TorchRuntime(1)


@pytest.fixture(scope="module")
def served(tmp_path_factory):
    contender = Bento()
    handle = contender.start(
        tmp_path_factory.mktemp("bentoml"), Config(workers=1, threads=2), list(ALL_MODELS)
    )
    yield contender, handle
    contender.stop(handle)


def _golden_check(contender, handle, workload) -> None:
    for index in range(4):
        request = request_for(workload, index)
        status, payload, content_type = dispatch(
            request.route, request.body, request.content_type, GOLDEN
        )
        got_status, got_body, got_type = client.post(
            handle.port,
            contender.path_for(request.route),
            request.body,
            request.content_type,
        )
        verdict = verify.compare(status, payload, got_status, got_body, content_type or got_type)
        assert verdict.ok, f"bentoml {workload.id} #{index}: {verdict.reason}"


@pytest.mark.parametrize("workload", WORKLOADS, ids=lambda workload: workload.id)
def test_every_workload_matches_the_golden_output(served, workload) -> None:
    _golden_check(*served, workload)


def test_fifty_sequential_classify_requests_succeed(served) -> None:
    contender, handle = served
    for index in range(50):
        request = request_for(WORKLOADS[0], index)
        status, _, _ = client.post(
            handle.port, contender.path_for(request.route), request.body, request.content_type
        )
        assert status == 200, f"request {index} answered {status}"


def test_stop_leaves_no_listener_and_no_children(tmp_path) -> None:
    contender = Bento()
    handle = contender.start(tmp_path, Config(workers=2, threads=1), [])
    pids = descendants(handle.process.pid)
    assert len(pids) >= 3  # uv, the bentoml parent and its workers
    contender.stop(handle)
    assert listener_free(handle.port)
    for pid in pids:
        with pytest.raises(ProcessLookupError):
            os.kill(pid, 0)


def test_f8_a_config_over_the_budget_is_refused(tmp_path) -> None:
    with pytest.raises(OverBudget):
        Bento().start(tmp_path, Config(workers=4, threads=2), [])


def test_f6_a_killed_server_is_visible_to_the_caller(tmp_path) -> None:
    contender = Bento()
    handle = contender.start(tmp_path, Config(workers=1, threads=1), [])
    # BentoML's supervisor (circus) setsid()s its arbiter and workers, so killing the process
    # group alone leaves the server serving (a real BentoML property): kill the whole tree.
    for pid in reversed(handle.pids()):
        os.kill(pid, signal.SIGKILL)
    handle.process.wait(10)
    time.sleep(0.5)
    try:
        with pytest.raises(OSError):
            client.post(handle.port, "/infer", b"{}", "application/json", timeout=3)
    finally:
        contender.stop(handle)
