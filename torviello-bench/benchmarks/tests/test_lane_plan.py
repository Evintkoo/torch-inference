# Copyright (c) 2026 Torviello.
"""The lane's decisions: frozen durations, the A/A block, the control and slowed-arm checks, the
graded calibration and the exit code (FR-13, FR-14, H11).

Every input is a literal series or a real file in a temp directory; the live paths (engines,
rivals, `oha`) are not started here.
"""

import json

import pytest
from benchlib import frozen, lane, lane_plan
from benchlib.lane import CellVerdict, LaneStopped, RunCell


def cell(rps: float, p99: float = 10.0, errors: int = 0, shed: int = 0) -> RunCell:
    return RunCell(rps, p99 / 2, p99 * 0.9, p99, 1000, errors, shed)


def test_cell_key_is_the_workload_prefix_and_the_client_count() -> None:
    assert lane_plan.cell_key("w2-classify-resnet18", 128) == "w2/128"


def test_durations_come_from_the_slowest_named_arm_and_are_capped_per_kind() -> None:
    burn = {("engine", 1): cell(900.0), ("a", 1): cell(100.0), ("b", 1): cell(80.0)}
    burn |= {("engine", 8): cell(900.0), ("a", 8): cell(5.0), ("b", 8): cell(50.0)}
    plan = lane_plan.durations_for(burn, (1, 8), ["a", "b"], "w2-classify-resnet18")
    assert plan == {1: (13, False), 8: (120, True)}  # 1000 / 80 = 12.5; 200 s needed: capped, p95
    real = lane_plan.durations_for(burn, (8,), ["a", "b"], "w7-detect-real")
    assert real == {8: (200, False)}  # the real-model ceiling is 600 s
    fast = lane_plan.durations_for(burn, (1,), ["engine"], "w7-detect-real")
    assert fast == {1: (60, False)}  # FR-11: a real-model cell lasts at least 60 s
    assert lane_plan.durations_for(burn, (1,), ["engine"], "w2-classify-resnet18") == {
        1: (12, False)
    }


def full_plan(seconds: int = 20, p95: tuple[int, ...] = ()) -> dict[int, tuple[int, bool]]:
    return {k: (seconds, k in p95) for k in lane.LANE_CONCURRENCIES}


def test_frozen_values_round_trip_through_the_hash_checked_file(tmp_path) -> None:
    values = lane_plan.freeze_values({"w1-x": full_plan(12), "w2-y": full_plan(120, (128,))})
    assert values["cell_seconds"]["w2/128"] == 120 and values["p95_cells"] == ["w2/128"]
    path = tmp_path / "frozen.json"
    frozen.write_frozen(path, values)  # the ceilings of frozen.py hold
    (loaded,) = lane_plan.load_sources([path])
    assert lane_plan.frozen_plan("w2-y", [loaded]) == full_plan(120, (128,))
    assert lane_plan.frozen_plan("w1-x", [loaded]) == full_plan(12)
    assert lane_plan.frozen_plan("w3-z", [loaded]) is None  # not frozen yet
    missing = lane_plan.missing_workloads(["w1-x", "w3-z", "w4-q"], [loaded])
    assert missing == ["w3-z", "w4-q"]


def test_a_partly_frozen_workload_stops_the_lane_in_phase_freeze() -> None:
    partial = {"cell_seconds": {"w1/1": 12, "w1/2": 12}}
    with pytest.raises(LaneStopped) as stopped:
        lane_plan.frozen_plan("w1-x", [partial])
    assert (stopped.value.phase, stopped.value.exit_code) == ("freeze", 1)


def test_an_edited_or_missing_frozen_file_stops_the_lane_in_phase_freeze(tmp_path) -> None:
    path = tmp_path / "frozen.json"
    frozen.write_frozen(path, lane_plan.freeze_values({"w1-x": full_plan(12)}))
    path.write_text(path.read_text(encoding="utf-8").replace("12", "13"), encoding="utf-8")
    for bad in (path, tmp_path / "absent.json"):  # F13: edited; and a source that is not there
        with pytest.raises(LaneStopped) as stopped:
            lane_plan.load_sources([bad])
        assert (stopped.value.phase, stopped.value.exit_code) == ("freeze", 1)


def pair_round(a_offset: float = 1.0, calls: list[int] | None = None):
    """A measured round: the same engine twice, `engine` scaled by `a_offset` in rps."""

    def measure(run: int) -> dict[tuple[str, int], RunCell]:
        if calls is not None:
            calls.append(run)
        jitter = 1 + 0.01 * (run % 3 - 1)
        return {
            ("engine", 8): cell(1000.0 * jitter * a_offset),
            ("engine-b", 8): cell(1000.0),
        }

    return measure


def test_the_aa_block_logs_one_lane_aa_line_per_cell_and_reports_the_band() -> None:
    logged: list[str] = []
    quiet = lane_plan.aa_block(pair_round(), "w2-classify-resnet18", (8,), logged.append)
    assert quiet[8].in_band
    (line,) = (json.loads(x) for x in logged)
    assert line["event"] == "lane_aa" and line["clients"] == 8 and line["in_band"] is True
    assert set(line) == {"event", "workload", "clients", "ratio_rps", "ratio_p99", "in_band"}
    logged.clear()
    noisy = lane_plan.aa_block(pair_round(1.06), "w2-classify-resnet18", (8,), logged.append)
    assert not noisy[8].in_band  # F15
    events = [json.loads(x) for x in logged]
    assert [e["event"] for e in events] == ["lane_void", "lane_aa"]
    assert events[0]["reason"] == "aa_gate" and events[1]["in_band"] is False


def test_a_noisy_aa_block_is_repeated_then_stops_the_lane_in_phase_aa_gate() -> None:
    logged: list[str] = []
    calls: list[int] = []
    with pytest.raises(LaneStopped) as stopped:
        lane_plan.run_aa_gate(pair_round(1.06, calls), "w2-x", 8, logged.append)
    assert (stopped.value.phase, stopped.value.exit_code) == ("aa_gate", 1)
    assert len(calls) == lane.LANE_RUNS * lane.MAX_VOIDS  # never waived: repeated, then stopped
    calls.clear()
    lane_plan.run_aa_gate(pair_round(1.0, calls), "w2-x", 8, logged.append)
    assert len(calls) == lane.LANE_RUNS  # one block when the band holds


def test_a_block_that_turns_quiet_on_the_second_attempt_passes() -> None:
    state = {"n": 0}

    def measure(run: int) -> dict[tuple[str, int], RunCell]:
        state["n"] += 1
        return pair_round(1.06 if state["n"] <= lane.LANE_RUNS else 1.0)(run)

    lane_plan.run_aa_gate(measure, "w2-x", 8, lambda _: None)
    assert state["n"] == 2 * lane.LANE_RUNS


def test_the_control_passes_only_when_every_cell_reads_as_expected() -> None:
    inside, outside = lane.AaResult(1.0, 1.0, True), lane.AaResult(0.6, 1.5, False)
    assert lane_plan.control_check({2: inside, 8: inside}, expect_in_band=True) == []
    assert lane_plan.control_check({2: inside, 8: outside}, expect_in_band=True) == [
        "c=8 is out of band (rps 0.600, p99 1.500)"
    ]
    assert lane_plan.control_check({2: outside, 8: outside}, expect_in_band=False) == []
    assert lane_plan.control_check({2: outside, 8: inside}, expect_in_band=False) == [
        "c=8 is inside the band although one arm is slowed"
    ]


def verdict_of(won: bool, ratio: float) -> CellVerdict:
    return CellVerdict("compute", ratio, ratio, 1.0, 0.01, won, "fastapi-torch", False)


def test_a_slowed_arm_must_be_reported_a_loss() -> None:
    assert lane_plan.slowed_check("gross", verdict_of(False, 0.55)) == []
    assert lane_plan.slowed_check("graded", verdict_of(False, 1.09)) == []
    assert lane_plan.slowed_check("gross", verdict_of(False, 0.85)) == [
        "ratio 0.850 is above T_SLOW_GROSS 0.80"
    ]
    assert lane_plan.slowed_check("graded", verdict_of(True, 1.12)) == ["reported won"]
    assert lane_plan.slowed_check("gross", verdict_of(True, 0.5)) == ["reported won"]
    assert lane_plan.SLOWED_ARMS["gross"] == (
        {"TORCH_INFERENCE_PERMITS": "1", "TORCH_INTRA_THREADS": "1"},
        8,
    )


def grid_measure(slowdowns: dict[tuple[str, str], float]):
    def measure(env):
        key = (env["TORCH_INFERENCE_PERMITS"], env["TORCH_INTRA_THREADS"])
        return [cell(100.0 / slowdowns.get(key, 3.0)) for _ in range(lane.LANE_RUNS)]

    return measure


def test_the_graded_arm_is_calibrated_from_the_grid_and_recorded() -> None:
    grid = lane_plan.graded_grid()
    assert len(grid) == len(set(map(tuple, map(sorted, (g.items() for g in grid)))))
    assert all(set(g) == {"TORCH_INFERENCE_PERMITS", "TORCH_INTRA_THREADS"} for g in grid)
    tuned = [cell(100.0)] * lane.LANE_RUNS
    measure = grid_measure({("4", "3"): 1.16, ("2", "1"): 1.05})
    arm = lane_plan.calibrate(measure, tuned, 1.2)
    assert dict(arm.env) == {"TORCH_INFERENCE_PERMITS": "4", "TORCH_INTRA_THREADS": "3"}
    record = lane_plan.graded_record(arm, tuned, 1.2)
    assert record["graded_arm"]["env"] == dict(arm.env)
    assert record["graded_arm"]["slowdown"] == pytest.approx(1.16)
    assert record["graded_arm"]["r_tuned"] == 1.2
    with pytest.raises(ValueError, match="cannot be calibrated"):
        lane_plan.calibrate(grid_measure({}), tuned, 1.2)


def test_the_recorded_graded_arm_is_read_back_from_frozen_values(tmp_path) -> None:
    tuned = [cell(100.0)] * lane.LANE_RUNS
    arm = lane_plan.calibrate(grid_measure({("3", "2"): 1.15}), tuned, 1.0)
    path = tmp_path / "frozen.json"
    frozen.write_frozen(path, lane_plan.graded_record(arm, tuned, 1.0))
    (loaded,) = lane_plan.load_sources([path])
    assert lane_plan.graded_env([loaded]) == dict(arm.env)
    with pytest.raises(LaneStopped) as stopped:
        lane_plan.graded_env([{"cell_seconds": {}}])
    assert stopped.value.phase == "freeze"


def test_workload_tokens_accept_ids_prefixes_and_commas() -> None:
    ids = ["w1-a", "w2-b", "w7-detect-real", "w8-stt-real"]
    assert lane_plan.resolve_workloads(["w7,w8"], ids) == ["w7-detect-real", "w8-stt-real"]
    assert lane_plan.resolve_workloads(["w2-b", "w1"], ids) == ["w1-a", "w2-b"]
    assert lane_plan.resolve_workloads(None, ids) == ids
    with pytest.raises(ValueError, match="w9"):
        lane_plan.resolve_workloads(["w9"], ids)


def test_cell_and_verdict_lines_follow_the_plan_event_table() -> None:
    row = cell(812.5, 21.4)
    line = json.loads(lane_plan.cell_line("w2-classify-resnet18", "engine", 32, 3, row))
    assert line == {
        "event": "lane_cell", "workload": "w2-classify-resnet18", "class": "compute",
        "contender": "engine", "clients": 32, "run": 3, "rps": 812.5, "p99_ms": 21.4,
        "samples": 1000, "ok": 1000, "errors": 0, "shed": 0,
    }  # fmt: skip
    done = lane_plan.verdict_line("w2-classify-resnet18", 32, verdict_of(True, 1.2))
    parsed = json.loads(done)
    assert parsed["event"] == "lane_verdict" and parsed["won"] is True
    assert parsed["class"] == "compute" and parsed["clients"] == 32
    assert len(done.encode()) <= lane.MAX_LINE_BYTES


def test_the_exit_code_is_one_when_any_cell_is_not_won_unless_informational() -> None:
    won, lost = verdict_of(True, 1.2), verdict_of(False, 1.0)
    assert lane_plan.exit_code({"w2": {1: won, 2: won}}) == 0
    assert lane_plan.exit_code({"w2": {1: won}, "w3": {8: lost}}) == lane.EXIT_FAILED
    info = lane.lane_verdict(
        "compute", [cell(1000.0)] * 3, {"r": [cell(500.0)] * 3}, informational=True
    )
    assert lane_plan.exit_code({"w2": {1: info}}) == 0  # no verdict, nothing to fail
