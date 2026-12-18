# Copyright (c) 2026 Torviello.
"""T-RUN-*, T-CLAIM-1: verdicts come from the beat rule only; unsupported claims fail the lint."""

from benchlib.campaign import State, cell_key, summarize, verdicts
from benchlib.claims import lint
from benchlib.workloads import WORKLOADS

W = WORKLOADS[1]


def _row(rps: float, p99: float = 5.0) -> dict[str, float]:
    return {
        "rps": rps,
        "p50_ms": 1.0,
        "p95_ms": 2.0,
        "p99_ms": p99,
        "ok": 100,
        "errors": 0,
        "generator_busy": 0.1,
        "rss_peak_bytes": 2e8,
    }


def _state(engine: list[float], rival: list[float], slow_rival_tail: float = 5.0) -> State:
    state = State.empty()
    state.cells[cell_key(W.id, "engine", 8)] = [_row(v) for v in engine]
    state.cells[cell_key(W.id, "rival-a", 8)] = [_row(v, slow_rival_tail) for v in rival]
    state.cells[cell_key(W.id, "rival-b", 8)] = [_row(v) for v in [50, 51, 52, 53, 54]]
    for who in ("engine", "rival-a", "rival-b"):
        state.parity[f"{W.id}|{who}"] = {"verdict": "pass", "max_abs_diff": 0.0}
    return state


def test_clear_win_is_a_beat_against_the_fastest_rival() -> None:
    out = verdicts(
        _state([120, 121, 122, 123, 124], [100, 101, 102, 103, 104]),
        [W],
        ["rival-a", "rival-b"],
        "engine",
        (8,),
    )
    assert out[0]["fastest_rival"] == "rival-a" and out[0]["beat"] is True


def test_the_target_is_the_fastest_rival_not_the_slowest() -> None:
    out = verdicts(
        _state([60, 61, 62, 63, 64], [100, 101, 102, 103, 104]),
        [W],
        ["rival-a", "rival-b"],
        "engine",
        (8,),
    )
    assert out[0]["fastest_rival"] == "rival-a" and out[0]["beat"] is False and out[0]["ratio"] < 1


def test_a_failed_cell_is_not_silently_ranked() -> None:
    state = _state([120] * 5, [100] * 5)
    del state.cells[cell_key(W.id, "rival-a", 8)]
    out = verdicts(state, [W], ["rival-a", "rival-b"], "engine", (8,))
    assert out[0]["fastest_rival"] == "rival-b"


def test_summarize_reports_median_and_spread() -> None:
    summary = summarize([_row(100), _row(110), _row(90)])
    assert (
        summary["median"]["rps"] == 100 and summary["min_rps"] == 90 and summary["max_rps"] == 110
    )


def test_claim_lint_f7_rejects_a_claim_with_no_verdict() -> None:
    assert lint("Torviello is the fastest inference server.", {"verdicts": []})


def test_claim_lint_accepts_a_scoped_claim_with_a_verdict() -> None:
    text = "On this host (Apple M4, 2026-12-03, LOCAL-ONLY) the engine is faster in 3 tests."
    assert lint(text, {"verdicts": [{"beat": True}]}) == []


def test_claim_lint_ignores_negated_statements() -> None:
    assert lint("It does not beat the rival here.", {"verdicts": []}) == []


def test_a_rival_that_failed_parity_is_never_the_fastest() -> None:
    state = _state([120] * 5, [500] * 5)
    state.parity[f"{W.id}|rival-a"]["verdict"] = "reject"
    out = verdicts(state, [W], ["rival-a", "rival-b"], "engine", (8,))
    assert out[0]["fastest_rival"] == "rival-b"


def test_f9_a_contender_over_the_memory_budget_fails_its_cell() -> None:
    import pytest
    from benchlib.measure import ContenderFailed, enforce_memory

    enforce_memory("rival", 3 * 2**30)
    with pytest.raises(ContenderFailed):
        enforce_memory("rival", 5 * 2**30)


def test_burn_in_rows_never_reach_a_verdict() -> None:
    """T-BI-1: a slow burn-in row for the engine changes no verdict value."""
    state = _state([80, 80, 80, 80, 80], [72, 72, 72, 72, 72])
    base = verdicts(state, [W], ["rival-a", "rival-b"], "engine", (8,))
    state.burn_in[cell_key(W.id, "engine", 8)] = [_row(1.0, 900.0)]
    state.burn_in[cell_key(W.id, "rival-a", 8)] = [_row(1000.0, 0.1)]
    assert verdicts(state, [W], ["rival-a", "rival-b"], "engine", (8,)) == base
    assert base[0]["beat"] is True


def test_old_state_without_burn_in_loads(tmp_path) -> None:
    """T-BI-3: a state file written before burn-in existed still loads, with nothing recorded."""
    old = tmp_path / "state.json"
    old.write_text(
        '{"cells": {}, "parity": {}, "group": {}, "failures": [], "hosts": [], "done": []}',
        encoding="utf-8",
    )
    state = State.load(old)
    assert state.burn_in == {}
    assert state.burn_in_hosts == []
    state.save(old)
    assert State.load(old).burn_in == {}


def test_protocol_defaults_keep_five_measured_runs_and_one_burn_in() -> None:
    """H5/FR4: the burn-in is added; the number of measured runs is unchanged."""
    from benchlib.campaign import RULE, Protocol

    assert (Protocol().runs, Protocol().burn_in) == (5, 1)
    assert (RULE.margin, RULE.alpha) == (1.05, 0.05)


def test_limits_name_the_burn_in_round_only_when_one_was_recorded() -> None:
    """The page limit about the thrown-away round appears exactly when burn-in rows exist."""
    from benchlib.report import limits_for

    state = _state([80] * 5, [72] * 5)
    assert not any("thrown away" in text for text in limits_for(state, [{}]))
    state.burn_in[cell_key(W.id, "engine", 8)] = [_row(50.0)]
    assert any("thrown away" in text for text in limits_for(state, [{}]))


def test_f1_a_flipped_logit_is_rejected_by_the_real_parity_gate() -> None:
    """F1 runs the real gate against a real faulty server, with the fields the gate reads."""
    from benchlib import faults

    assert faults._parity_fault("flip") == "parity reject"
