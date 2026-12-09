# Copyright (c) 2026 Torviello.
"""T-ROUTE-*: /detect, /stt and /tts each have a pinned model on every contender, the same
protocol, and a parity gate that rejects a perturbed output (ticket 0064, H6, F6 pattern)."""

from __future__ import annotations

import hashlib
import json

import pytest
from benchlib import campaign, compete, faults
from benchlib.workloads import BY_ID, request_for
from pipelines import registry
from pipelines.routes import dispatch

ROUTES = {
    "w4-detect": ("/detect", registry.DEMO_DETECTOR, registry.TASK_DETECTION),
    "w5-stt": ("/stt", registry.DEMO_STT, registry.TASK_TRANSCRIPTION),
    "w6-tts": ("/tts", registry.DEMO_TTS, registry.TASK_SYNTHESIS),
}
IDS = list(ROUTES)
MANIFEST = json.loads((registry.fixtures_dir() / "manifest.json").read_text())


def sha(path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


@pytest.mark.parametrize("workload_id", IDS)
def test_t_route_1_the_workload_pins_one_model_by_digest(workload_id: str) -> None:
    route, model_id, task = ROUTES[workload_id]
    workload = BY_ID[workload_id]
    assert (workload.route, workload.model_id) == (route, model_id)
    assert registry.spec(model_id).task == task
    # TorchScript asset (engine, FastAPI/LitServe/BentoML/TorchServe torch) and ONNX (ORT rival)
    assert sha(registry.torchscript_path(model_id)) == MANIFEST["engine_asset_sha256"][model_id]
    assert sha(registry.onnx_path(model_id)) == MANIFEST["files"][f"{model_id}.onnx"]["sha256"]


def test_t_route_2_every_contender_is_reachable_on_every_route() -> None:
    assert set(compete.RIVALS) <= set(compete.FACTORIES) and len(compete.RIVALS) == 5
    for cid, factory in compete.FACTORIES.items():
        contender = factory()
        for route, _, _ in ROUTES.values():
            path = contender.path_for(route) if hasattr(contender, "path_for") else route
            assert path.endswith(route.lstrip("/")), (cid, route, path)


def test_t_route_3_torchserve_builds_one_model_per_new_route() -> None:
    from benchlib.contenders import torchserve_server  # noqa: PLC0415

    models = [model for _, model, _ in ROUTES.values()]
    assert torchserve_server._routes_for(models) == ["detect", "stt", "tts"]


def test_t_route_4_the_campaign_runs_the_new_cells_with_the_same_protocol() -> None:
    chosen = compete.select_workloads(IDS)
    assert [w.id for w in chosen] == IDS
    protocol = campaign.Protocol()
    assert (protocol.burn_in, protocol.runs) == (1, 5)  # burn-in then 5 interleaved runs
    assert protocol.concurrencies == (1, 2)


@pytest.mark.parametrize("workload_id", IDS)
def test_t_route_5_parity_gate_passes_a_faithful_server(workload_id: str) -> None:
    # The instrument must be able to pass, or its rejections prove nothing.
    assert faults._parity_fault("none", workload_id) == "parity pass"


# flip: one score, one transcript, one PCM sample; fp16: only detect carries float scores
PERTURBED = [(w, "flip") for w in IDS] + [("w4-detect", "fp16")]


@pytest.mark.parametrize(("workload_id", "mode"), PERTURBED)
def test_t_route_6_f6_parity_gate_rejects_a_perturbed_output(workload_id: str, mode: str) -> None:
    assert faults._parity_fault(mode, workload_id) == "parity reject"


@pytest.mark.parametrize("workload_id", IDS)
def test_t_route_7_the_perturbation_changes_exactly_the_response(workload_id: str) -> None:
    request = request_for(BY_ID[workload_id], 0)
    _, payload, _ = dispatch(request.route, request.body, request.content_type, faults.GOLDEN)
    assert faults._tamper(payload, "flip") != payload
    assert faults._tamper(payload, "none") == payload


def test_t_route_8_the_fault_table_has_a_row_per_new_route() -> None:
    ids = {row[0] for row in faults.PLAN_ROUTES}
    assert len(ids) == 3


def test_t_route_9_the_spec_rows_exist_and_trace_to_rp_016() -> None:
    spec = registry.REPO_ROOT / "torviello-bench" / "specifications"
    table = (spec / "acceptance-criteria.md").read_text(encoding="utf-8")
    check = (spec / "checks" / "AC-BENCH-10.md").read_text(encoding="utf-8")
    feature = next((spec / "features").glob("*.feature")).read_text(encoding="utf-8")
    assert "AC-BENCH-10" in table and "RP-016" in check
    for scenario in (
        "Measure every route with an equivalent pinned model",
        "Reject a perturbed output on every route",
        "Run the new routes under the same protocol",
    ):
        assert scenario in feature
