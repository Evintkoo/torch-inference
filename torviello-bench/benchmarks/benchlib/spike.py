# Copyright (c) 2026 Torviello.
"""Paired in-process timer for forward-time spikes (T-CUST-2).

Every round runs every variant once, in a freshly shuffled order, and keeps that round's median.
Only ratios between variants of one run mean anything; absolute milliseconds depend on host load.
"""

from __future__ import annotations

import random
import time
from collections.abc import Callable
from dataclasses import dataclass

from .stats import median


@dataclass(frozen=True)
class Stats:
    median: float  # median of the round medians, ms
    low: float  # smallest round median
    high: float  # largest round median
    rounds: tuple[float, ...]


@dataclass(frozen=True)
class Ratio:
    ratio: float  # baseline median / variant median: above 1 is faster than the baseline
    separated: bool  # round-median ranges do not overlap the baseline's


def paired_time(
    variants: dict[str, Callable[[], object]],
    rounds: int = 5,
    iters: int = 40,
    warmup: int = 10,
    seed: int = 0,
) -> dict[str, Stats]:
    order = list(variants)
    rng = random.Random(seed)  # noqa: S311 - run order, not security
    for name in order:
        for _ in range(warmup):
            variants[name]()
    per_round: dict[str, list[float]] = {name: [] for name in order}
    for _ in range(rounds):
        rng.shuffle(order)
        for name in order:
            fn, samples = variants[name], []
            for _ in range(iters):
                start = time.perf_counter()
                fn()
                samples.append((time.perf_counter() - start) * 1000)
            per_round[name].append(median(samples))
    return {name: Stats(median(r), min(r), max(r), tuple(r)) for name, r in per_round.items()}


def compare(stats: dict[str, Stats], baseline: str) -> dict[str, Ratio]:
    base = stats[baseline]
    return {
        name: Ratio(base.median / s.median, s.high < base.low or s.low > base.high)
        for name, s in stats.items()
    }
