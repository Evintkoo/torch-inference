# Copyright (c) 2026 Torviello.
"""The request cases (one per route and input) and the helpers that run and parse them."""

from __future__ import annotations

import json
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from benchlib.process_eval import inputs
from benchlib.process_eval.engine_proc import (
    CORS_ORIGIN,
    DEMO_AFFINE,
    DEMO_CLS,
    DEMO_DET,
    DEMO_STT,
    DEMO_TTS,
    RESNET,
    Engine,
    Http,
    op,
)
from benchlib.process_eval.sampler import (
    ProcessResult,
    measure,
)

# ---------------------------------------------------------------- request rows


@dataclass(frozen=True)
class Case:
    pid: str
    name: str
    area: str
    method: str
    path: str
    body: tuple[bytes, str] | None = None
    auth: str = "valid"  # valid | none | bad
    n: int = 200
    notes: str = ""
    concurrency: int = 1


def cases(n: int) -> list[Case]:
    png32 = inputs.image(32, 32)
    jpg224 = inputs.image(224, 224, "JPEG")
    png64 = inputs.image(64, 64)
    big = inputs.image(1024, 1024, "JPEG")
    wav1, wav10 = inputs.wav(1.0), inputs.wav(10.0)
    heavy = max(20, n // 4)
    return [
        Case("E30", "GET /health/live (liveness)", "Health", "GET", "/health/live", auth="none", n=n * 5),
        Case("E31", "GET /health (status)", "Health", "GET", "/health", auth="none", n=n * 5),
        Case("E32", "GET /health/ready (readiness + accelerator)", "Health", "GET", "/health/ready", auth="none", n=n * 5),
        Case("E33", "GET /models (catalog list)", "Catalog", "GET", "/models", n=n * 5),
        Case("E34", "GET /models/{id} (catalog entry)", "Catalog", "GET", f"/models/{RESNET}", n=n * 5),
        Case("E35", "GET /models/{id}/status (acquisition status)", "Acquisition", "GET", f"/models/{RESNET}/status", n=n * 5),
        Case("E36", "GET /metrics (Prometheus render)", "Observability", "GET", "/metrics", auth="none", n=n * 5),
        Case("E37", "GET /system (system info)", "System", "GET", "/system", n=n * 5),
        Case("E38", "GET /openapi.yaml (contract)", "Docs", "GET", "/openapi.yaml", auth="none", n=n * 2),
        Case("E39", "GET /docs (Scalar page)", "Docs", "GET", "/docs", auth="none", n=n * 2),
        Case("E40", "GET /assets/scalar.js (static bundle)", "Docs", "GET", "/assets/scalar.js", auth="none", n=n),
        Case("E41", "Auth reject: no bearer token (401)", "Auth", "GET", "/models", auth="none", n=n * 5),
        Case("E42", "Auth reject: bad HS256 signature (401)", "Auth", "GET", "/models", auth="bad", n=n * 5),
        Case("E43", "Unknown route (404 after auth)", "Routing", "GET", "/no/such/route", n=n * 5),
        Case("E44", "Wrong method (405)", "Routing", "DELETE", "/health/live", auth="none", n=n * 5),
        Case("E45", "Not implemented route (501 /v1/chat/completions)", "Routing", "POST", "/v1/chat/completions", body=(b"{}", "application/json"), n=n * 5),
        Case("E46", "Body over limit (413)", "Transport limits", "POST", "/classify", body=inputs.classify(DEMO_CLS, [b"\0" * (17 * 1024 * 1024)]), n=max(10, n // 10),
             notes="17 MiB multipart vs 16 MiB INFERENCE_MAX_BODY_BYTES."),
        Case("E47", "Invalid image bytes (400 decode failure)", "Validation", "POST", "/classify", body=inputs.classify(DEMO_CLS, [b"not an image" * 10]), n=n * 2),
        Case("E48", "Task mismatch (409 detect on a classifier)", "Validation", "POST", "/detect", body=inputs.detect(DEMO_CLS, png64), n=n * 2),
        Case("E50", "POST /classify demo 32x32, 1 image", "Classify", "POST", "/classify", body=inputs.classify(DEMO_CLS, [png32]), n=n * 2),
        Case("E51", "POST /classify demo 32x32, 8 images", "Classify", "POST", "/classify", body=inputs.classify(DEMO_CLS, [inputs.image(32, 32, seed=s) for s in range(8)]), n=n),
        Case("E52", "POST /classify ResNet-18 224x224 JPEG, 1 image", "Classify", "POST", "/classify", body=inputs.classify(RESNET, [jpg224]), n=n),
        Case("E53", "POST /classify ResNet-18, 8 images in one request", "Classify", "POST", "/classify", body=inputs.classify(RESNET, [inputs.image(224, 224, "JPEG", seed=s) for s in range(8)]), n=heavy),
        Case("E54", "POST /classify ResNet-18, 1024x1024 JPEG (decode + resize heavy)", "Classify", "POST", "/classify", body=inputs.classify(RESNET, [big]), n=heavy,
             notes="Before 21983166 a 1024x1024 PNG (3.1 MB) was answered 400 invalid_input by the multipart extractor's 2 MiB default; since then the configured body limit applies to every extractor."),
        Case("E55", "POST /classify ResNet-18, 8 concurrent clients (one op = 8 requests)", "Classify", "POST", "/classify", body=inputs.classify(RESNET, [jpg224]), n=heavy, concurrency=8,
             notes="Wall per op = time for a wave of 8 parallel 1-image requests; CPU util shows cores used."),
        Case("E56", "POST /api/v1/classify alias (demo, 1 image)", "Classify", "POST", "/api/v1/classify", body=inputs.classify(DEMO_CLS, [png32]), n=n),
        Case("E57", "POST /detect demo 64x64 (forward + NMS)", "Detect", "POST", "/detect", body=inputs.detect(DEMO_DET, png64), n=n * 2),
        Case("E58", "POST /infer affine float32 [1,1024] JSON", "Tensor", "POST", "/infer", body=inputs.tensor(DEMO_AFFINE, [1, 1024]), n=n * 2),
        Case("E59", "POST /infer affine float32 [1,3,128,128] JSON (49k values, 1 MB)", "Tensor", "POST", "/infer", body=inputs.tensor(DEMO_AFFINE, [1, 3, 128, 128]), n=heavy,
             notes="Before 21983166 [1,3,224,224] (3.1 MB JSON) was refused 413 by the Bytes extractor's 2 MiB default even with INFERENCE_MAX_BODY_BYTES=16 MiB; since then the configured limit applies."),
        Case("E60", "POST /stt demo, 1 s 16 kHz WAV", "Speech-to-text", "POST", "/stt", body=inputs.stt(DEMO_STT, wav1), n=n),
        Case("E61", "POST /stt demo, 10 s 16 kHz WAV", "Speech-to-text", "POST", "/stt", body=inputs.stt(DEMO_STT, wav10), n=heavy),
        Case("E62", "POST /stt demo, 1 s 44.1 kHz WAV (resample path)", "Speech-to-text", "POST", "/stt", body=inputs.stt(DEMO_STT, inputs.wav(1.0, 44100)), n=n),
        Case("E63", "POST /tts demo, PCM (audio/L16)", "Text-to-speech", "POST", "/tts", body=inputs.tts(DEMO_TTS, "hello world"), n=n),
        Case("E64", "POST /tts demo, WAV container", "Text-to-speech", "POST", "/tts", body=inputs.tts(DEMO_TTS, "hello world", "wav"), n=n),
        Case("E65", "POST /tts/stream demo (chunked)", "Text-to-speech", "POST", "/tts/stream", body=inputs.tts(DEMO_TTS, "hello world"), n=n),
        Case("E66", "POST /classify demo, protobuf wire (1 image)", "Wire", "POST", "/classify", body=inputs.classify_protobuf(DEMO_CLS, [png32]), n=n * 2,
             notes="application/x-protobuf ClassifyRequest; compare with E50 (multipart) for the wire cost."),
        Case("E67", "POST /classify ResNet-18, protobuf wire (1 image)", "Wire", "POST", "/classify", body=inputs.classify_protobuf(RESNET, [jpg224]), n=n),
        Case("E75", "CORS preflight (OPTIONS /classify with Origin)", "Middleware", "OPTIONS", "/classify", auth="none", n=n * 5,
             notes="Origin = the configured cors_allowed_origin."),
    ]  # fmt: skip


def run_case(engine: Engine, case: Case, warmup: int) -> ProcessResult:
    headers = {
        "valid": engine.headers,
        "none": {},
        "bad": {"Authorization": f"Bearer {engine.token[:-4]}AAAA"},
    }[case.auth]
    if case.method == "OPTIONS":
        headers = {"Origin": CORS_ORIGIN, "Access-Control-Request-Method": "POST",
                   "Access-Control-Request-Headers": "authorization,content-type"}  # fmt: skip
    body, ctype = case.body if case.body else (None, None)
    if case.concurrency == 1:
        operation = op(Http(engine.port), case.method, case.path, body, ctype, headers)
    else:
        clients = [Http(engine.port) for _ in range(case.concurrency)]
        pool = ThreadPoolExecutor(case.concurrency)

        def operation() -> str:
            results = list(
                pool.map(lambda c: c.call(case.method, case.path, body, ctype, headers)[0], clients)
            )
            return "/".join(sorted({str(s) for s in results}))

    return measure(engine.ps, case.pid, case.name, case.area, operation, case.n, warmup, case.notes)


def run_case_once(engine: Engine, client: Http, case: Case) -> None:
    body, ctype = case.body if case.body else (None, None)
    client.call(case.method, case.path, body, ctype, engine.headers)


def parse_events(log: Path, offset: int) -> list[dict[str, Any]]:
    with log.open("rb") as handle:
        handle.seek(offset)
        lines = handle.read().decode(errors="replace").splitlines()
    events = []
    for line in lines:
        try:
            record = json.loads(line)
        except json.JSONDecodeError:
            continue
        events.append(record.get("fields", {}))
    return events
