# Copyright (c) 2026 Torviello.
"""T-STAT-*: the rank test and the beat rule decide a ranking, so they are
checked against values computed by hand from the permutation definition."""

import pytest
from benchlib.stats import BeatRule, beat_verdict, latin_square, mann_whitney_greater, median


def test_total_separation_n5_gives_the_exact_minimum_p() -> None:
    # C(10, 5) = 252 equally likely rank assignments; one gives full separation.
    p = mann_whitney_greater([10, 11, 12, 13, 14], [1, 2, 3, 4, 5])
    assert p == pytest.approx(1 / 252)


def test_identical_samples_are_not_significant() -> None:
    assert mann_whitney_greater([5, 5, 5, 5, 5], [5, 5, 5, 5, 5]) > 0.5


def test_reversed_samples_give_p_near_one() -> None:
    assert mann_whitney_greater([1, 2, 3, 4, 5], [10, 11, 12, 13, 14]) == pytest.approx(1.0)


def test_ties_use_midranks_and_stay_a_probability() -> None:
    p = mann_whitney_greater([3, 3, 4, 5, 6], [1, 2, 3, 3, 4])
    assert 0.0 < p < 0.5


def test_median_of_even_and_odd() -> None:
    assert median([3, 1, 2]) == 2
    assert median([4, 1, 2, 3]) == 2.5


RULE = BeatRule(margin=1.05, alpha=0.05)


def test_clear_win_beats() -> None:
    v = beat_verdict(
        [120, 121, 122, 123, 124], [100, 101, 102, 103, 104], [2.0] * 5, [2.5] * 5, RULE
    )
    assert v.beat and v.ratio == pytest.approx(122 / 102)


def test_identical_never_beats() -> None:
    v = beat_verdict([100] * 5, [100] * 5, [2.0] * 5, [2.0] * 5, RULE)
    assert not v.beat


def test_margin_below_threshold_does_not_beat_even_if_separated() -> None:
    v = beat_verdict(
        [103, 104, 105, 106, 107], [100, 100.5, 101, 101.5, 102], [2.0] * 5, [2.0] * 5, RULE
    )
    assert v.p_value < 0.05 and v.ratio < 1.05 and not v.beat


def test_worse_p99_blocks_a_throughput_win() -> None:
    v = beat_verdict(
        [120, 121, 122, 123, 124], [100, 101, 102, 103, 104], [9.0] * 5, [2.5] * 5, RULE
    )
    assert not v.beat


def test_overlapping_runs_do_not_beat() -> None:
    v = beat_verdict(
        [100, 130, 105, 128, 110], [104, 108, 126, 99, 120], [2.0] * 5, [2.0] * 5, RULE
    )
    assert not v.beat


def test_latin_square_every_contender_sees_every_position() -> None:
    names = ["a", "b", "c", "d", "e"]
    runs = [latin_square(names, run) for run in range(5)]
    for position in range(5):
        assert sorted(order[position] for order in runs) == sorted(names)
    assert all(sorted(order) == sorted(names) for order in runs)
