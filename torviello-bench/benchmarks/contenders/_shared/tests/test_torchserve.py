# Copyright (c) 2026 Torviello.
"""C2 TorchServe: a real JVM front end and Python workers match the golden outputs."""

import itertools
import os
import signal
import time

import pytest
import suite
from benchlib import client
from benchlib.contenders.base import Config, OverBudget, descendants, listener_free
from benchlib.contenders.torchserve_server import TorchServe
from benchlib.workloads import WORKLOADS, request_for
from pipelines import wire
from pipelines.registry import ALL_MODELS


@pytest.fixture(scope="module")
def served(tmp_path_factory):
    contender = TorchServe()
    handle = contender.start(
        tmp_path_factory.mktemp("torchserve"), Config(workers=1, threads=2), list(ALL_MODELS)
    )
    yield contender, handle
    contender.stop(handle)


SERVED_BY_ROUTE: dict[str, int] = {}


@pytest.mark.parametrize("workload", WORKLOADS, ids=lambda workload: workload.id)
def test_every_workload_matches_the_golden_output(served, workload) -> None:
    contender, handle = served
    # Each route is its own TorchServe model with its own worker process, so the response
    # `request_id` counter is per route: line the golden counter up with that route's worker.
    done = SERVED_BY_ROUTE.get(workload.route, 0)
    wire._request_ids = itertools.count(done + 1)
    suite.assert_matches_golden(contender, handle, workload)
    SERVED_BY_ROUTE[workload.route] = done + suite.SAMPLES


def test_path_for_maps_a_route_to_the_predictions_url() -> None:
    assert TorchServe().path_for("/classify") == "/predictions/classify"


def test_a_refused_request_keeps_its_status(served) -> None:
    contender, handle = served
    status, body, _ = client.post(
        handle.port, contender.path_for("/infer"), b"{not json", "application/json"
    )
    assert status == 400, body


def test_one_worker_serves_fifty_sequential_classify_requests(served) -> None:
    contender, handle = served
    for index in range(50):
        request = request_for(WORKLOADS[0], index % 4)
        status, body, _ = client.post(
            handle.port, contender.path_for(request.route), request.body, request.content_type
        )
        assert status == 200, body[:200]


def test_stop_leaves_no_listener_and_no_children(tmp_path) -> None:
    contender = TorchServe()
    handle = contender.start(tmp_path, Config(workers=2, threads=1), ["engine-demo-tts"])
    pids = descendants(handle.process.pid)
    assert len(pids) >= 4  # uv, torchserve, the JVM and its workers
    contender.stop(handle)
    deadline = time.time() + 10
    while time.time() < deadline and any(_alive(pid) for pid in pids):
        time.sleep(0.1)
    assert listener_free(handle.port)
    for pid in pids:
        with pytest.raises(ProcessLookupError):
            os.kill(pid, 0)


def _alive(pid: int) -> bool:
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    return True


def test_f8_a_config_over_the_budget_is_refused(tmp_path) -> None:
    with pytest.raises(OverBudget):
        TorchServe().start(tmp_path, Config(workers=4, threads=2), [])


def test_f6_a_killed_server_is_visible_to_the_caller(tmp_path) -> None:
    contender = TorchServe()
    handle = contender.start(tmp_path, Config(workers=1, threads=1), ["engine-demo-affine"])
    os.killpg(handle.process.pid, signal.SIGKILL)
    handle.process.wait(10)
    with pytest.raises(OSError):
        client.post(handle.port, "/predictions/infer", b"{}", "application/json", timeout=3)
    contender.stop(handle)
