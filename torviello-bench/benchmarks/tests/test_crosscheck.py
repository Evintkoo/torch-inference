# Copyright (c) 2026 Torviello.
"""T-LANE-05, 06, 10: the independent generator, the slowed arms and the A/A control.

Offline half only: every input is a literal series, a literal config grid or a dead port. The live
halves (a real engine against oha: `lane --crosscheck`; the slowed engine on a real run) need a
quiet host and are listed as undone in the task report.
"""

import ast
import json
from pathlib import Path

import pytest
from benchlib import crosscheck, lane
from benchlib.crosscheck import ArmConfig
from benchlib.lane import RunCell


def cell(rps: float, p99: float = 10.0) -> RunCell:
    return RunCell(rps, p99 / 2, p99 * 0.9, p99, 1000, 0)


def series(rps: float, p99: float = 10.0, jitter: float = 0.0) -> list[RunCell]:
    return [cell(rps * (1 + jitter * (i - 3) / 3), p99) for i in range(7)]


def test_static_crosscheck_imports_nothing_from_loadgen() -> None:
    source = Path(crosscheck.__file__).read_text(encoding="utf-8")
    imported = set()
    for node in ast.walk(ast.parse(source)):
        if isinstance(node, ast.Import):
            imported |= {alias.name for alias in node.names}
        elif isinstance(node, ast.ImportFrom):
            imported |= {node.module or "", *(f"{node.module}.{a.name}" for a in node.names)}
    assert not any("loadgen" in name for name in imported)


def test_t_lane_05_a_dead_port_measures_zero_requests_per_second() -> None:
    # a real client against a port nobody listens on: transport errors are not throughput
    assert crosscheck.independent_rps("http://127.0.0.1:9/x", b"{}", "application/json", 2, 1) == 0


def test_t_lane_05_agree_is_within_three_percent_and_a_doubled_oha_result_is_a_mismatch() -> None:
    logged: list[str] = []
    assert crosscheck.agree(100.0, 102.9, log=logged.append) is True
    assert crosscheck.agree(100.0, 97.1, log=logged.append) is True
    assert logged == []
    assert crosscheck.agree(100.0, 103.1, log=logged.append) is False
    logged.clear()
    # F7: an oha result with rps doubled
    assert crosscheck.agree(200.0, 100.0, log=logged.append) is False
    record = json.loads(logged[0])
    assert record["event"] == "crosscheck_mismatch" and record["rel_diff"] == pytest.approx(0.5)
    assert crosscheck.agree(0.0, 0.0) is False  # no throughput on either side proves nothing
    assert crosscheck.T_XCHECK == 0.03


def grid_arm(slowdown: float, permits: int) -> ArmConfig:
    tuned = 100.0
    return ArmConfig({"TORCH_INFERENCE_PERMITS": str(permits)}, series(tuned / slowdown))


TUNED = series(100.0)


def test_t_lane_06_calibrate_graded_picks_the_arm_inside_the_tolerance() -> None:
    grid = [grid_arm(1.05, 4), grid_arm(1.16, 3), grid_arm(1.30, 2), grid_arm(2.0, 1)]
    assert crosscheck.calibrate_graded(TUNED, grid) is grid[1]
    # a strong tuned engine (1.4x over the rival) needs a slowdown of 1.4 / 1.05 = 1.333
    assert crosscheck.calibrate_graded(TUNED, grid + [grid_arm(1.34, 5)], r_tuned=1.4).env == {
        "TORCH_INFERENCE_PERMITS": "5"
    }
    assert crosscheck.graded_target(1.2) == 1.15
    assert crosscheck.graded_target(1.4) == pytest.approx(1.4 / 1.05)


def test_t_lane_06_calibrate_graded_raises_when_no_grid_point_lands_in_tolerance() -> None:
    with pytest.raises(ValueError, match="cannot be calibrated"):
        crosscheck.calibrate_graded(TUNED, [grid_arm(1.05, 4), grid_arm(1.30, 2)])
    with pytest.raises(ValueError, match="cannot be calibrated"):
        crosscheck.calibrate_graded(TUNED, [])


def test_t_lane_06_a_slowed_engine_is_reported_as_a_loss() -> None:
    rival = {"fastapi-torch": series(100.0, 10.0)}
    tuned = lane.lane_verdict("compute", series(125.0, 8.0), rival)
    assert tuned.won is True
    gross = lane.lane_verdict("compute", series(55.0, 20.0), rival)  # permits=1, intra=1
    assert gross.won is False and gross.ratio_median <= 0.80  # T_SLOW_GROSS
    assert tuned.ratio_median >= 1.25 * gross.ratio_median
    graded = lane.lane_verdict("compute", series(125.0 / 1.15, 8.0), rival)  # 1.15x slower
    assert graded.won is False and graded.ratio_median == pytest.approx(1.087, abs=1e-3)


def test_t_lane_10_an_engine_against_itself_is_in_band_and_a_slowed_arm_is_not() -> None:
    logged: list[str] = []
    same = lane.aa_gate(series(100.0, jitter=0.01), series(100.0), logged.append)
    assert same.in_band and logged == []
    # F15: one arm on TORCH_INTRA_THREADS=1
    slowed = lane.aa_gate(series(60.0, 16.0), series(100.0, 10.0), logged.append)
    assert not slowed.in_band
    assert json.loads(logged[0])["reason"] == "aa_gate"
