# Copyright (c) 2026 Torviello.
"""T-CUST-2: the paired timer must be able to fail (a slower variant shows, a clone does not)."""

from __future__ import annotations

import pytest
import torch
from benchlib.spike import compare, paired_time

_A = torch.randn(512, 512)
_BIG = torch.randn(32_000_000)


@pytest.fixture(autouse=True)
def one_thread():
    # A single thread keeps a loaded host from adding barrier noise to a sub-10 ms workload.
    before = torch.get_num_threads()
    torch.set_num_threads(1)
    yield
    torch.set_num_threads(before)


def _base() -> torch.Tensor:
    return _A @ _A


def test_t_cust_2_an_extra_big_clone_is_slower_beyond_spread() -> None:
    stats = paired_time(
        {"base": _base, "slow": lambda: (_base(), _BIG.clone())}, iters=15, rounds=9
    )
    row = compare(stats, "base")["slow"]
    assert row.ratio < 1.0 and row.separated


def test_t_cust_2_a_clone_of_the_baseline_is_within_spread() -> None:
    stats = paired_time({"base": _base, "same": lambda: _base().clone()}, iters=15, rounds=9)
    row = compare(stats, "base")["same"]
    assert not row.separated


def test_order_is_randomized_per_round_and_seeded() -> None:
    seen: list[list[str]] = []
    calls: list[str] = []
    variants = {n: (lambda n=n: calls.append(n)) for n in "abcd"}
    paired_time(variants, rounds=6, iters=1, warmup=0, seed=3)
    seen = [calls[i : i + 4] for i in range(0, len(calls), 4)]
    assert len({tuple(s) for s in seen}) > 1
    calls.clear()
    paired_time(variants, rounds=6, iters=1, warmup=0, seed=3)
    assert [calls[i : i + 4] for i in range(0, len(calls), 4)] == seen
