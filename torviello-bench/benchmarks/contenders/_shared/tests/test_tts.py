# Copyright (c) 2026 Torviello.
"""POST /tts: PCM and WAV bytes equal the real engine's response over the corpus."""

from __future__ import annotations

import logging

import numpy as np
from pipelines import corpus, routes

LOG = logging.getLogger(__name__)


# Torch must be byte-identical. ORT's own sin() differs from libtorch's by a few ulp, which moves a
# rounded 16-bit sample by at most one step; the WAV header and length must still be identical.
MAX_SAMPLE_DIFF = {"torch": 0, "ort": 1}


def test_audio_bytes_are_identical(engine, runtime):
    worst, differing, total = 0, 0, 0
    for request in corpus.tts_requests() + corpus.tts_variants():
        status, headers, body = engine.post(request.route, request.body, request.content_type)
        mine_status, payload, content_type = routes.dispatch(
            request.route, request.body, request.content_type, runtime
        )
        assert status == mine_status == 200
        assert headers["content-type"] == content_type
        assert headers["x-sample-rate"] == "24000"
        assert len(body) == len(payload)
        total += 1
        if body != payload:
            differing += 1
            ours = np.frombuffer(payload, dtype=np.uint8)
            theirs = np.frombuffer(body, dtype=np.uint8)
            assert (ours[:44] == theirs[:44]).all() or content_type != "audio/wav"
            ours = np.frombuffer(payload[len(payload) % 2 :], dtype="<i2").astype(int)
            theirs = np.frombuffer(body[len(body) % 2 :], dtype="<i2").astype(int)
            worst = max(worst, int(np.abs(ours - theirs).max()))
    LOG.info(f"tts {runtime.kind}: {differing}/{total} responses differ, max sample diff {worst}")
    assert worst <= MAX_SAMPLE_DIFF[runtime.kind], f"{runtime.kind}: max sample diff {worst}"
