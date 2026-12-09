# Copyright (c) 2026 Torviello.
"""POST /detect: pipeline output equals the real engine's response over the corpus."""

from __future__ import annotations

import logging

from differential import run_json_case
from pipelines import corpus

LOG = logging.getLogger(__name__)


def test_detections_match_the_engine(engine, runtime, tolerance):
    requests = corpus.detect_requests() + corpus.detect_variants()
    worst = max(run_json_case(engine, runtime, request, tolerance) for request in requests)
    LOG.info(f"detect {runtime.kind}: max abs diff {worst:.3g}")
