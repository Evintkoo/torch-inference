# Copyright (c) 2026 Torviello.
"""POST /detect (multipart: image, model_id, thresholds), success path (port of api/detect)."""

from __future__ import annotations

import numpy as np

from . import imaging, multipart, registry
from .runtime import Runtime
from .wire import JSON, PipelineError, envelope, f32_json

DEFAULT_CONFIDENCE = 0.25
DEFAULT_IOU = 0.45
DEFAULT_MAX_DETECTIONS = 300
MAX_DETECTIONS = 1_000
_f = np.float32


def _unit_interval(text: str) -> float:
    try:
        value = _f(float(text.strip()))
    except ValueError as error:
        raise PipelineError(400, "threshold is not a number") from error
    if not 0.0 <= value <= 1.0:
        raise PipelineError(400, "threshold out of range")
    return value


def _iou(a: tuple, b: tuple) -> np.float32:
    left, top = max(a[0], b[0]), max(a[1], b[1])
    right, bottom = min(a[0] + a[2], b[0] + b[2]), min(a[1] + a[3], b[1] + b[3])
    intersection = max(right - left, _f(0.0)) * max(bottom - top, _f(0.0))
    union = a[2] * a[3] + b[2] * b[3] - intersection
    return _f(0.0) if union <= 0.0 else intersection / union


def _candidate(row, labels, scale, threshold):
    scores = row[5:]
    class_id = int(np.argmax(scores))  # first maximum wins, as the engine's strict `>` fold
    confidence = min(max(row[4] * scores[class_id], _f(0.0)), _f(1.0))
    if not np.isfinite(confidence) or confidence < threshold:
        return None
    cx, cy, w, h = row[0], row[1], row[2], row[3]
    if not all(np.isfinite(v) for v in (cx, cy, w, h)) or w <= 0.0 or h <= 0.0:
        return None
    iw, ih, sx, sy = scale
    two = _f(2.0)
    x1 = min(max((cx - w / two) * sx, _f(0.0)), iw)
    y1 = min(max((cy - h / two) * sy, _f(0.0)), ih)
    x2 = min(max((cx + w / two) * sx, _f(0.0)), iw)
    y2 = min(max((cy + h / two) * sy, _f(0.0)), ih)
    if x2 <= x1 or y2 <= y1:
        return None
    return class_id, confidence, (x1, y1, x2 - x1, y2 - y1)


def decode_rows(
    rows: np.ndarray,
    labels: list[str],
    image_size: tuple[int, int],
    input_size: tuple[int, int],
    confidence: np.float32,
    iou: np.float32,
    max_detections: int,
) -> list[dict[str, object]]:
    """Score, threshold, rescale, suppress per class, cap; ordered by confidence then row index."""
    width = 5 + len(labels)
    iw, ih = _f(image_size[0]), _f(image_size[1])
    scale = (iw, ih, iw / _f(input_size[0]), ih / _f(input_size[1]))
    found = []
    for index, row in enumerate(rows.reshape(-1, width)):
        candidate = _candidate(row, labels, scale, confidence)
        if candidate:
            found.append((index, *candidate))
    found.sort(key=lambda item: (-float(item[2]), item[0]))
    kept: list[tuple] = []
    for _, class_id, score, box in found:
        if len(kept) >= max_detections:
            break
        if not any(other[0] == class_id and _iou(other[2], box) > iou for other in kept):
            kept.append((class_id, score, box))
    return [
        {
            "class_id": class_id,
            "label": labels[class_id] if class_id < len(labels) else f"class_{class_id}",
            "confidence": f32_json(score),
            "box": {
                "x": f32_json(box[0]),
                "y": f32_json(box[1]),
                "width": f32_json(box[2]),
                "height": f32_json(box[3]),
            },
        }
        for class_id, score, box in kept
    ]


def _parse_limit(text: str) -> int:
    try:
        limit = int(text.strip())
    except ValueError as error:
        raise PipelineError(400, "max_detections is not an integer") from error
    if not 1 <= limit <= MAX_DETECTIONS:
        raise PipelineError(400, "max_detections out of range")
    return limit


def _read_form(
    body: bytes, content_type: str
) -> tuple[bytes | None, str | None, object, object, int]:
    """(image, model_id, confidence, iou, max_detections), validated as the engine does."""
    image: bytes | None = None
    model_id: str | None = None
    confidence, iou, limit = _f(DEFAULT_CONFIDENCE), _f(DEFAULT_IOU), DEFAULT_MAX_DETECTIONS
    for part in multipart.parse(body, content_type):
        if part.name == "image":
            if image is not None or not part.data:
                raise PipelineError(400, "exactly one non-empty image is required")
            if part.content_type and not part.content_type.startswith("image/"):
                raise PipelineError(415, "part is not an image")
            image = part.data
        elif part.name == "model_id":
            model_id = part.text().strip()
        elif part.name == "confidence_threshold":
            confidence = _unit_interval(part.text())
        elif part.name == "iou_threshold":
            iou = _unit_interval(part.text())
        elif part.name == "max_detections":
            limit = _parse_limit(part.text())
    return image, model_id, confidence, iou, limit


def handle(body: bytes, content_type: str, runtime: Runtime) -> tuple[int, dict | bytes, str]:
    image, model_id, confidence, iou, limit = _read_form(body, content_type)
    if not model_id or image is None:
        raise PipelineError(400, "model_id and image are required")
    spec = runtime.spec(model_id)
    if spec.task != registry.TASK_DETECTION:
        raise PipelineError(409, "model does not serve detection")
    decoded = imaging.decode(image)
    tensor = imaging.normalize(decoded, spec)[None]
    output = runtime.forward(model_id, tensor)
    labels = runtime.labels(model_id)
    if output.size % (5 + len(labels)) or not np.isfinite(output).all():
        raise PipelineError(500, "unexpected model output")
    detections = decode_rows(
        output, labels, decoded.size, (spec.width, spec.height), confidence, iou, limit
    )
    return (
        200,
        envelope({"detection_count": len(detections), "detections": detections}, model_id),
        JSON,
    )
