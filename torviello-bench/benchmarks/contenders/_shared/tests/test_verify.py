# Copyright (c) 2026 Torviello.
"""T-PAR-*: the parity gate accepts equal outputs, rejects F1 (flipped logit) and F5 (fp16)."""

import json

import numpy as np
from benchlib.verify import compare

GOLDEN = {"results": [{"labels": [{"label": "a", "score": 0.7}, {"label": "b", "score": 0.3}]}]}


def _body(payload: dict) -> bytes:
    return json.dumps(payload).encode()


def test_equal_output_passes() -> None:
    assert compare(200, GOLDEN, 200, _body(GOLDEN), "application/json").ok


def test_f1_one_flipped_score_is_rejected() -> None:
    flipped = json.loads(_body(GOLDEN))
    flipped["results"][0]["labels"][0]["score"] = 0.3
    verdict = compare(200, GOLDEN, 200, _body(flipped), "application/json")
    assert not verdict.ok and verdict.max_abs_diff > 0.3


def test_f1_a_swapped_label_is_rejected_even_with_equal_scores() -> None:
    swapped = json.loads(_body(GOLDEN))
    swapped["results"][0]["labels"][0]["label"] = "z"
    assert not compare(200, GOLDEN, 200, _body(swapped), "application/json").ok


def test_f5_fp16_rounded_scores_are_rejected() -> None:
    golden = {"scores": [float(np.float32(0.123456789)), 0.3333333]}
    rounded = {"scores": [float(np.float16(value)) for value in golden["scores"]]}
    assert not compare(
        200, golden, 200, _body(rounded), "application/json", tolerance=1e-5, relative=1e-5
    ).ok


def test_status_mismatch_is_rejected() -> None:
    assert not compare(200, GOLDEN, 500, b"{}", "application/json").ok


def test_pcm_one_lsb_passes_two_fails() -> None:
    import struct

    def wav(samples: list[int]) -> bytes:
        return (
            b"RIFFxxxxWAVEfmt "
            + b"\x00" * 16
            + b"data"
            + struct.pack("<I", len(samples) * 2)
            + struct.pack(f"<{len(samples)}h", *samples)
        )

    golden = wav([10, 20, 30])
    assert compare(200, golden, 200, wav([11, 20, 29]), "audio/wav").ok
    assert not compare(200, golden, 200, wav([12, 20, 30]), "audio/wav").ok


def test_volatile_meta_fields_are_ignored_but_other_meta_is_not() -> None:
    golden = {"meta": {"latency_ms": 0, "request_id": "a", "model_id": "m"}, "x": 1.0}
    same = {"meta": {"latency_ms": 106, "request_id": "z", "model_id": "m"}, "x": 1.0}
    other = {"meta": {"latency_ms": 1, "request_id": "z", "model_id": "other"}, "x": 1.0}
    assert compare(200, golden, 200, _body(same), "application/json").ok
    assert not compare(200, golden, 200, _body(other), "application/json").ok


def test_raw_l16_pcm_one_lsb_passes_two_fails() -> None:
    import struct

    def raw(samples: list[int]) -> bytes:
        return struct.pack(f"<{len(samples)}h", *samples)

    kind = "audio/L16; rate=24000; channels=1"
    assert compare(200, raw([5, -5, 100]), 200, raw([6, -5, 99]), kind).ok
    assert not compare(200, raw([5, -5, 100]), 200, raw([5, -5, 103]), kind).ok
    assert not compare(200, raw([5, -5]), 200, raw([5, -5, 1]), kind).ok


def test_f5_fp16_rounding_of_small_scores_is_rejected_by_the_relative_tolerance() -> None:
    golden = {"scores": [0.00123456, 0.00098765, 0.00111111, 0.00134567, 0.00101234]}
    rounded = {"scores": [float(np.float16(value)) for value in golden["scores"]]}
    assert not compare(200, golden, 200, _body(rounded), "application/json").ok


def test_runtime_noise_of_3e6_relative_passes() -> None:
    golden = {"scores": [0.00123456, 0.7]}
    noisy = {"scores": [0.00123456 * (1 + 2.8e-6), 0.7 * (1 - 2.8e-6)]}
    assert compare(200, golden, 200, _body(noisy), "application/json").ok
