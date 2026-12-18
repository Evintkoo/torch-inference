# Copyright (c) 2026 Torviello.
"""POST /classify: pipeline output equals the real engine's response over the corpus."""

from __future__ import annotations

import logging

import pytest
from differential import run_json_case
from pipelines import corpus, registry, routes
from pipelines.wire import PipelineError

LOG = logging.getLogger(__name__)


@pytest.mark.parametrize("model_id", [registry.DEMO_CLASSIFIER, registry.BENCH_RESNET])
def test_single_image_requests_match_the_engine(engine, runtime, tolerance, model_id):
    worst = max(
        run_json_case(engine, runtime, request, tolerance)
        for request in corpus.classify_requests(model_id)
    )
    LOG.info(f"classify {model_id} {runtime.kind}: max abs diff {worst:.3g}")


def test_batches_and_top_k_match_the_engine(engine, runtime, tolerance):
    for request in corpus.classify_variants(registry.DEMO_CLASSIFIER):
        run_json_case(engine, runtime, request, tolerance)


def test_wrong_image_size_is_a_clear_error(runtime):
    request = corpus.classify_requests(registry.DEMO_CLASSIFIER, size=64, n=1)[0]
    status, payload, _ = routes.dispatch(request.route, request.body, request.content_type, runtime)
    assert status == 422 and "resize" in payload["error"]["message"]


def test_pipeline_error_type_carries_the_status():
    assert PipelineError(400, "x").status == 400
