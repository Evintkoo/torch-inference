# Copyright (c) 2026 Torviello.
"""T-TUNE-*: a configuration is chosen from repeated rounds over every campaign concurrency."""

import pytest
from benchlib import tuning
from benchlib.contenders.base import Config
from benchlib.hostgate import HostBusy


def test_t_tune_1_score_sums_every_campaign_concurrency() -> None:
    rounds = [{1: 60.0, 2: 70.0}, {1: 62.0, 2: 72.0}, {1: 61.0, 2: 71.0}]
    assert tuning.score(rounds) == pytest.approx(61.0 + 71.0)
    assert set(tuning.TUNE_CONCURRENCIES) == {1, 2}


def test_t_tune_2_median_ignores_one_outlier_round() -> None:
    rounds = [{1: 100.0, 2: 100.0}, {1: 100.0, 2: 100.0}, {1: 20.0, 2: 20.0}]
    assert tuning.score(rounds) == pytest.approx(200.0)


def test_t_tune_3_spread_above_threshold_aborts() -> None:
    steady = [{1: 100.0, 2: 100.0}, {1: 104.0, 2: 104.0}, {1: 98.0, 2: 98.0}]
    wild = [{1: 100.0, 2: 100.0}, {1: 40.0, 2: 40.0}, {1: 98.0, 2: 98.0}]
    tuning.require_stable(Config(1, 2), steady)
    with pytest.raises(HostBusy, match="1x2"):
        tuning.require_stable(Config(1, 2), wild)


def test_choose_prefers_the_higher_score_and_then_fewer_workers() -> None:
    steady = {1: 50.0, 2: 70.0}
    per_config = {
        Config(1, 2): [steady, steady, steady],
        Config(2, 1): [{1: 40.0, 2: 80.0}] * 3,
    }
    assert tuning.choose(per_config) == Config(1, 2)  # equal scores: fewer workers wins
    per_config[Config(2, 1)] = [{1: 45.0, 2: 90.0}] * 3
    assert tuning.choose(per_config) == Config(2, 1)


def test_the_stable_threshold_is_the_plan_value() -> None:
    assert tuning.TUNE_ROUNDS == 3
    assert tuning.T_SPREAD == pytest.approx(0.15)


def test_resume_reads_finished_workloads_and_starts_empty_without_a_file(tmp_path) -> None:
    path = tmp_path / "tuned.partial.json"
    assert tuning.load_partial(path) == {}
    path.write_text('{"engine": {"w1": {"workers": 2, "threads": 1}}}', encoding="utf-8")
    assert tuning.load_partial(path) == {"engine": {"w1": {"workers": 2, "threads": 1}}}


def test_t_adapt_1_an_adaptive_config_shares_the_budget_instead_of_multiplying_it() -> None:
    assert Config(2, 2, adaptive=True).within_budget(2)  # 2 permits share 2 threads
    assert not Config(2, 2).within_budget(2)  # fixed 2x2 would use 4 cores
    assert not Config(2, 3, adaptive=True).within_budget(2)


def test_t_adapt_2_only_the_engine_offers_the_adaptive_point_and_it_can_win() -> None:
    from benchlib.contenders.engine import Engine

    assert Config(2, 2, adaptive=True) in Engine.extra_grid
    steady = {1: 60.0, 2: 80.0}
    per_config = {
        Config(1, 2): [{1: 60.0, 2: 62.0}] * 3,
        Config(2, 1): [{1: 45.0, 2: 80.0}] * 3,
        Config(2, 2, adaptive=True): [steady] * 3,
    }
    assert tuning.choose(per_config) == Config(2, 2, adaptive=True)


def test_t_adapt_3_the_frozen_file_keeps_the_adaptive_flag(tmp_path) -> None:
    path = tmp_path / "tuned.json"
    tuning.freeze(path, {"engine": {"w2": {"workers": 2, "threads": 2, "adaptive": True}}})
    assert tuning.load(path)["engine"]["w2"] == Config(2, 2, adaptive=True)
    path.write_text('{"engine": {"w2": {"workers": 1, "threads": 2}}}', encoding="utf-8")
    assert tuning.load(path)["engine"]["w2"] == Config(1, 2)
