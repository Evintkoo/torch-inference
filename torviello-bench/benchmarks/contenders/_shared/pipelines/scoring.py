# Copyright (c) 2026 Torviello.
"""Softmax and top-k ranking (ports of runtime/output.rs and api/classify rank)."""

from __future__ import annotations

import numpy as np

from .wire import f32_json


def softmax_rows(logits: np.ndarray) -> np.ndarray:
    """Row softmax in f32: max, exp(x - max), sum, divide; a degenerate row becomes zeros."""
    logits = np.ascontiguousarray(logits, dtype=np.float32)
    exponentials = np.exp(logits - logits.max(axis=1, keepdims=True))
    totals = exponentials.sum(axis=1, keepdims=True, dtype=np.float32)
    bad = ~np.isfinite(totals) | (totals <= 0)
    result = exponentials / np.where(bad, np.float32(1.0), totals)
    return np.where(bad, np.float32(0.0), result).astype(np.float32)


def rank(probabilities: np.ndarray, labels: list[str], top_k: int) -> list[dict[str, object]]:
    """Per row: the `top_k` scores, highest first, ties by lower class index."""
    keep = min(top_k, probabilities.shape[1])
    results = []
    for index, row in enumerate(probabilities):
        order = np.argsort(-row, kind="stable")[:keep]
        results.append(
            {
                "index": index,
                "predictions": [
                    {
                        "label": labels[i] if i < len(labels) else f"class_{i}",
                        "score": f32_json(row[i]),
                    }
                    for i in order
                ],
            }
        )
    return results
