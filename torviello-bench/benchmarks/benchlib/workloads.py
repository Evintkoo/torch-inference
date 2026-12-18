# Copyright (c) 2026 Torviello.
"""The workloads: one real route per engine model that serves HTTP (W1..W6)."""

from __future__ import annotations

from dataclasses import dataclass

from pipelines import corpus, registry


@dataclass(frozen=True)
class Workload:
    id: str
    route: str
    model_id: str
    title: str
    plain: str


WORKLOADS = [
    Workload(
        "w1-classify-demo",
        "/classify",
        registry.DEMO_CLASSIFIER,
        "Image classification (demo model)",
        "Look at a small photo and say what it shows, on a very small model.",
    ),
    Workload(
        "w2-classify-resnet18",
        "/classify",
        registry.BENCH_RESNET,
        "Image classification (ResNet-18)",
        "Look at a photo and say what it shows, on a realistic model.",
    ),
    Workload(
        "w3-infer-affine",
        "/infer",
        registry.DEMO_AFFINE,
        "Tensor inference",
        "Run numbers through a model and return numbers.",
    ),
    Workload(
        "w4-detect",
        "/detect",
        registry.DEMO_DETECTOR,
        "Object detection",
        "Find and box every object in a photo.",
    ),
    Workload(
        "w5-stt",
        "/stt",
        registry.DEMO_STT,
        "Speech to text",
        "Turn one second of speech into text.",
    ),
    Workload(
        "w6-tts",
        "/tts",
        registry.DEMO_TTS,
        "Speech synthesis",
        "Turn a sentence into spoken audio.",
    ),
]
BY_ID = {workload.id: workload for workload in WORKLOADS}


def request_for(workload: Workload, index: int = 0) -> corpus.Request:
    """A representative corpus request; every contender is sent the same bytes."""
    builders = {
        "w1-classify-demo": lambda: corpus.classify_requests(workload.model_id),
        "w2-classify-resnet18": lambda: corpus.classify_requests(workload.model_id),
        "w3-infer-affine": lambda: corpus.infer_requests(workload.model_id),
        "w4-detect": corpus.detect_requests,
        "w5-stt": corpus.stt_requests,
        "w6-tts": corpus.tts_requests,
    }
    return builders[workload.id]()[index]
