# Copyright (c) 2026 Torviello.
"""POST /stt: pipeline output equals the real engine's response over the corpus."""

from __future__ import annotations

from differential import run_json_case
from pipelines import corpus, routes


def test_transcripts_match_the_engine(engine, runtime, tolerance):
    for request in corpus.stt_requests() + corpus.stt_variants():
        if request.expect_text:
            continue
        run_json_case(engine, runtime, request, tolerance)


def test_plain_text_format_matches_the_engine(engine, runtime):
    for request in [r for r in corpus.stt_variants() if r.expect_text]:
        status, headers, body = engine.post(request.route, request.body, request.content_type)
        mine_status, payload, content_type = routes.dispatch(
            request.route, request.body, request.content_type, runtime
        )
        assert status == mine_status == 200
        assert headers["content-type"] == content_type
        assert body == payload
