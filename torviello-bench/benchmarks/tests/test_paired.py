# Copyright (c) 2026 Torviello.
"""Iteration 3: the paired request-level comparison of two live engines."""

from pathlib import Path

import pytest

np = pytest.importorskip("numpy")
pytest.importorskip("psutil")

from benchlib.process_eval import paired  # noqa: E402  (needs the optional packages above)


def test_paired_order_is_balanced() -> None:
    orders = paired.pair_orders(2000)
    assert len(orders) == 2000
    assert abs(sum(orders) / 2000 - 0.5) < 0.03


def test_paired_ratio_ignores_common_drift() -> None:
    rng = np.random.default_rng(1)
    drift = np.linspace(1.0, 1.5, 2000)
    a = 100 * drift * rng.normal(1, 0.05, 2000)
    b = 100 * drift * rng.normal(1, 0.05, 2000)
    ratio, lo, hi = paired.paired_ratio(list(a), list(b))
    assert lo < 1 < hi
    assert abs(ratio - 1) < 0.02


def test_a_ten_percent_shift_is_detected_and_an_identical_pair_is_not() -> None:
    rng = np.random.default_rng(4)
    a = 100 * rng.normal(1, 0.05, 2000)
    slower = 1.1 * 100 * rng.normal(1, 0.05, 2000)
    same = 100 * rng.normal(1, 0.05, 2000)
    _, lo, _ = paired.paired_ratio(list(a), list(slower))
    assert lo > 1
    ratio, lo, hi = paired.paired_ratio(list(a), list(same))
    # A 95% interval misses 1 for one identical pair in twenty by design; the seed is fixed, so this is deterministic.
    assert lo < 1 < hi
    assert abs(ratio - 1) < 0.01


def test_paired_refuses_a_busy_host(tmp_path: Path) -> None:
    out = tmp_path / "out"
    code = paired.main(
        ["--a", "/nonexistent-a", "--b", "/nonexistent-b", "--out", str(out), "--max-load", "0"]
    )
    assert code == 3
    assert not (out / "paired.json").exists()


def test_a_row_is_marked_only_when_both_blocks_exclude_one() -> None:
    assert paired.mark([(1.2, 1.1, 1.3), (1.15, 1.05, 1.25)]) == "SLOWER"
    assert paired.mark([(0.8, 0.7, 0.9), (0.85, 0.75, 0.95)]) == "faster"
    assert paired.mark([(1.2, 1.1, 1.3), (1.02, 0.95, 1.1)]) == "overlap"
    assert paired.mark([(1.2, 1.1, 1.3), (0.8, 0.7, 0.9)]) == "overlap"
