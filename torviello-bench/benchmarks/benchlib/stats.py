# Copyright (c) 2026 Torviello.
"""Ranking statistics: an exact one-sided Mann-Whitney test and the beat rule
(AC-BENCH-09). Pure functions, no third-party dependency."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from itertools import combinations
from math import comb


def median(values: Sequence[float]) -> float:
    ordered = sorted(values)
    middle = len(ordered) // 2
    if len(ordered) % 2:
        return float(ordered[middle])
    return (ordered[middle - 1] + ordered[middle]) / 2


def _midranks(values: Sequence[float]) -> list[float]:
    order = sorted(range(len(values)), key=lambda index: values[index])
    ranks = [0.0] * len(values)
    start = 0
    while start < len(order):
        end = start
        while end + 1 < len(order) and values[order[end + 1]] == values[order[start]]:
            end += 1
        average = (start + end) / 2 + 1
        for position in range(start, end + 1):
            ranks[order[position]] = average
        start = end + 1
    return ranks


def mann_whitney_greater(first: Sequence[float], second: Sequence[float]) -> float:
    """Exact one-sided p-value that `first` is stochastically greater than `second`.

    Enumerates every assignment of the pooled midranks to the first sample, so ties
    are handled exactly; the sample sizes here (5 to 10 runs) keep it small.
    """
    n, m = len(first), len(second)
    pooled = list(first) + list(second)
    ranks = _midranks(pooled)
    observed = sum(ranks[:n])
    total = comb(n + m, n)
    at_least = sum(
        1
        for chosen in combinations(range(n + m), n)
        if sum(ranks[i] for i in chosen) >= observed - 1e-9
    )
    return at_least / total


@dataclass(frozen=True)
class BeatRule:
    margin: float
    alpha: float


@dataclass(frozen=True)
class BeatVerdict:
    ratio: float
    p_value: float
    engine_p99: float
    rival_p99: float
    beat: bool


def beat_verdict(
    engine_rps: Sequence[float],
    rival_rps: Sequence[float],
    engine_p99: Sequence[float],
    rival_p99: Sequence[float],
    rule: BeatRule,
) -> BeatVerdict:
    """AC-BENCH-09: a beat needs the median margin, a significant rank test and a p99 no worse."""
    ratio = median(engine_rps) / median(rival_rps)
    p_value = mann_whitney_greater(engine_rps, rival_rps)
    engine_tail, rival_tail = median(engine_p99), median(rival_p99)
    beat = ratio >= rule.margin and p_value < rule.alpha and engine_tail <= rival_tail
    return BeatVerdict(ratio, p_value, engine_tail, rival_tail, beat)


def latin_square(names: Sequence[str], run: int) -> list[str]:
    """Rotate the contender order each run so no contender always goes first or last."""
    shift = run % len(names)
    return list(names[shift:]) + list(names[:shift])
