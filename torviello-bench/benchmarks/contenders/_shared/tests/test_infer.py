# Copyright (c) 2026 Torviello.
"""POST /infer: pipeline output equals the real engine's response over the corpus."""

from __future__ import annotations

import logging

from differential import run_json_case
from pipelines import corpus, registry, routes

LOG = logging.getLogger(__name__)


def test_tensor_responses_match_the_engine(engine, runtime, tolerance):
    worst = max(
        run_json_case(engine, runtime, request, tolerance)
        for request in corpus.infer_requests() + corpus.infer_variants()
    )
    LOG.info(f"infer {runtime.kind}: max abs diff {worst:.3g}")


def test_linear_classifier_has_no_http_route_in_the_engine(engine, runtime):
    """engine-demo-tensor is a JSON reference classifier: /infer and /classify both refuse it."""
    infer = corpus.infer_requests(model_id=registry.TENSOR_MODEL, n=1, shape=(1, 4))[0]
    status, _, _ = engine.post(infer.route, infer.body, infer.content_type)
    assert status >= 400
    classify = corpus.classify_requests(registry.DEMO_CLASSIFIER, n=1)[0]
    body = classify.body.replace(registry.DEMO_CLASSIFIER.encode(), registry.TENSOR_MODEL.encode())
    status, _, _ = engine.post(classify.route, body, classify.content_type)
    assert status >= 400
    assert routes.dispatch(infer.route, infer.body, infer.content_type, runtime)[0] >= 400
