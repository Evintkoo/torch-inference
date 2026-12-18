# Copyright (c) 2026 Torviello.
"""The corpus is deterministic and sized as the plan requires."""

from __future__ import annotations

import hashlib

from pipelines import corpus, registry


def digest(requests) -> str:
    return hashlib.sha256(b"".join(r.body for r in requests)).hexdigest()


def test_corpus_is_deterministic_and_counted():
    for build in (
        lambda: corpus.classify_requests(registry.DEMO_CLASSIFIER),
        lambda: corpus.classify_requests(registry.BENCH_RESNET),
        corpus.detect_requests,
        corpus.stt_requests,
        corpus.tts_requests,
        corpus.infer_requests,
    ):
        first, second = build(), build()
        assert len(first) == 64 and digest(first) == digest(second)


def test_images_are_model_sized_pngs():
    for model_id in (registry.DEMO_CLASSIFIER, registry.BENCH_RESNET):
        size = registry.spec(model_id).height
        assert corpus.png_size(corpus.classify_requests(model_id)[0].body) == (size, size)
