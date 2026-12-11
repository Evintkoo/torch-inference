# Copyright (c) 2026 Torviello.
"""T-LANE-01..04, 08, 09, 11, 12: the concurrency lane's verdict, gates and void paths.

Every input is a literal series or literal text read by the real parser; nothing is stubbed.
"""

import argparse
import inspect
import json
import statistics

import pytest
from benchlib import lane
from benchlib.hostgate import HostBusy, HostLimits, check, parse_power
from benchlib.lane import RunCell
from benchlib.loadgen import GeneratorSaturated


def cell(rps: float, p99: float = 10.0, errors: int = 0, shed: int = 0) -> RunCell:
    return RunCell(rps, p99 / 2, p99 * 0.9, p99, 1000, errors, shed)


def series(values: list[float], p99: float = 10.0) -> list[RunCell]:
    return [cell(value, p99) for value in values]


# Engine is flat; the rival moves, so the engine spread stays inside T_LANE_SPREAD.
COMPUTE_WON = [1.06, 1.10, 1.12, 1.12, 1.13, 1.14, 1.15]
COMPUTE_MEDIAN_LOW = [1.00, 1.05, 1.09, 1.09, 1.09, 1.10, 1.12]
COMPUTE_HIDDEN_LOW_RUN = [1.04, 1.15, 1.15, 1.15, 1.15, 1.15, 1.15]
OVERHEAD_WON = [4.5, 5.5, 6.0, 6.0, 6.0, 6.5, 7.0]
OVERHEAD_MEDIAN_LOW = [4.2, 4.5, 4.9, 4.9, 4.9, 5.0, 5.1]
OVERHEAD_LOW_RUN = [3.9, 6.0, 6.0, 6.0, 6.0, 6.0, 6.0]


def verdict(cls: str, ratios: list[float], engine_p99: float, rival_p99: float = 10.0):
    engine_rps = 1000.0
    engine = [cell(engine_rps, engine_p99) for _ in ratios]
    rival = [cell(engine_rps / r, rival_p99) for r in ratios]
    return lane.lane_verdict(cls, engine, {"fastapi-torch": rival})


@pytest.mark.parametrize(
    ("cls", "ratios", "engine_p99", "won"),
    [
        ("compute", COMPUTE_WON, 10.0, True),
        ("compute", COMPUTE_MEDIAN_LOW, 10.0, False),
        ("compute", COMPUTE_HIDDEN_LOW_RUN, 10.0, False),
        ("compute", COMPUTE_WON, 11.0, False),
        ("overhead", OVERHEAD_WON, 4.0, True),
        ("overhead", OVERHEAD_MEDIAN_LOW, 4.0, False),
        ("overhead", OVERHEAD_LOW_RUN, 4.0, False),
        ("overhead", OVERHEAD_WON, 5.1, False),
    ],
)
def test_t_lane_01_a_cell_is_won_only_if_its_class_bar_holds_in_median_and_every_run(
    cls: str, ratios: list[float], engine_p99: float, won: bool
) -> None:
    result = verdict(cls, ratios, engine_p99)
    assert result.won is won
    assert result.ratio_min == pytest.approx(min(ratios))
    assert result.ratio_median == pytest.approx(statistics.median(ratios))
    assert result.cls == cls


def test_t_lane_01_series_length_and_class_are_enforced() -> None:
    for runs in (6, 8):
        with pytest.raises(ValueError, match="7"):
            lane.lane_verdict("compute", series([100.0] * runs), {"r": series([90.0] * runs)})
    with pytest.raises(ValueError, match="class"):
        lane.lane_verdict("memory", series([100.0] * 7), {"r": series([90.0] * 7)})
    with pytest.raises(ValueError, match="7"):
        lane.lane_verdict("compute", series([100.0] * 7), {"r": series([90.0] * 6)})


def test_t_lane_01_the_class_table_is_a_literal_and_matches_the_plan() -> None:
    assert dict(lane.CELL_CLASS) == {
        **dict.fromkeys(("w2", "w7", "w8", "w9"), "compute"),
        **dict.fromkeys(("w1", "w3", "w4", "w5", "w6"), "overhead"),
    }
    assert lane.workload_class("w2-classify-resnet18") == "compute"
    assert lane.workload_class("w6-tts") == "overhead"
    with pytest.raises(KeyError):
        lane.workload_class("w99-unknown")
    # the verdict takes its class from the caller, never from the results
    assert "CELL_CLASS" not in inspect.getsource(lane.lane_verdict)


def test_t_lane_01_an_unstable_engine_is_not_won() -> None:
    engine = series([1000, 1000, 1000, 1000, 1000, 1000, 1300])
    rival = series([800.0] * 7)
    result = lane.lane_verdict("compute", engine, {"r": rival})
    assert result.engine_spread > lane.T_LANE_SPREAD
    assert result.won is False


def test_t_lane_02_the_fastest_rival_is_fixed_by_median_and_a_failing_rival_is_flagged() -> None:
    engine = series([1000.0] * 7)
    slow = series([900, 900, 900, 900, 900, 900, 900])
    quick = series([700, 700, 700, 950, 950, 950, 950])  # median 950
    result = lane.lane_verdict("compute", engine, {"slow": slow, "quick": quick})
    assert result.fastest_rival == "quick"
    assert result.rival_failed is False
    # run-by-run ratio against the same rival: 1000/700 in run 0
    assert result.ratio_min == pytest.approx(1000 / 950)

    # a rival that "wins" at c=128 by erroring is compared on its ok-only throughput
    erroring = [RunCell(2000.0, 5, 9, 10, 500, 500, 0)] * 7  # ok-only 1000
    honest = series([990.0] * 7)
    flagged = lane.lane_verdict("compute", engine, {"erroring": erroring, "honest": honest})
    assert flagged.fastest_rival == "erroring"
    assert flagged.rival_failed is True
    assert flagged.ratio_median == pytest.approx(1.0)
    assert flagged.won is False


def test_t_lane_03_zero_check_names_every_violation_and_exempts_nothing() -> None:
    assert lane.zero_check(cell(100.0), 0) == []
    bad = RunCell(100.0, 1, 2, 3, 900, 4, 0, 2)
    names = lane.zero_check(bad, 5)
    assert any("failed" in name for name in names)
    assert any("429" in name for name in names)
    assert any("shed" in name for name in names)
    assert len(names) == 3
    assert list(inspect.signature(lane.zero_check).parameters) == ["cell", "shed_delta"]
    # an engine run with a failure can never be won
    engine = [cell(1000.0, errors=1)] + series([1000.0] * 6)
    assert lane.lane_verdict("compute", engine, {"r": series([800.0] * 7)}).won is False


def test_t_lane_03_the_engine_arm_pins_the_queue_limits() -> None:
    assert lane.LANE_ENGINE_ENV["TORCH_INFERENCE_QUEUE_WAIT_MS"] == "10000"
    assert lane.LANE_ENGINE_ENV["INFERENCE_MAX_QUEUE_DEPTH"] == "256"
    assert not any("LIMIT" in key for key in lane.LANE_ENGINE_ENV)


def test_t_lane_03_shed_counts_are_read_from_prometheus_text() -> None:
    text = (
        "# HELP inference_shed_total shed\n"
        "# TYPE inference_shed_total counter\n"
        'inference_shed_total{route="/classify"} 3\n'
        'inference_shed_total{route="/infer"} 4\n'
        'inference_shed_other_total{route="/x"} 100\n'
    )
    assert lane.parse_shed_total(text) == 7
    assert lane.parse_shed_total("# nothing\n") == 0


def test_t_lane_04_lane_lines_carry_no_body_or_path() -> None:
    row = cell(812.5, 21.4)
    line = lane.lane_line(
        "lane_cell",
        workload="w2-classify-resnet18",
        contender="fastapi-torch",
        concurrency=32,
        run=3,
        rps=row.rps,
        p99_ms=row.p99_ms,
        ok=row.ok,
        errors=row.errors,
        shed=row.shed,
    )
    assert len(line.encode()) <= 512
    parsed = json.loads(line)
    assert parsed["event"] == "lane_cell" and parsed["concurrency"] == 32
    for forbidden in ("body", "path", "refused", "/Users", ".pt"):
        assert forbidden not in line
    with pytest.raises(ValueError, match="field"):
        lane.lane_line("lane_cell", error="connection refused at /Users/x/model.pt")
    with pytest.raises(ValueError, match="string"):
        lane.lane_line("lane_cell", workload="x" * 200)
    with pytest.raises(ValueError, match="512"):
        lane.lane_line(
            "lane_cell", **dict.fromkeys(sorted(lane.LOG_FIELDS - lane.TEXT_FIELDS), 10**300)
        )


def aa_series(
    rps_offset: float = 1.0, p99_offset: float = 1.0
) -> tuple[list[RunCell], list[RunCell]]:
    jitter = [0.99, 1.0, 1.01, 1.0, 0.995, 1.005, 1.0]
    a = [cell(1000.0 * j * rps_offset, 10.0 * j * p99_offset) for j in jitter]
    b = [cell(1000.0, 10.0) for _ in jitter]
    return a, b


def test_t_lane_08_the_aa_gate_voids_a_noisy_block() -> None:
    logged: list[str] = []
    a, b = aa_series()
    good = lane.aa_gate(a, b, logged.append)
    assert good.in_band and logged == []
    for rps_offset, p99_offset in ((1.05, 1.0), (1.0, 1.04), (0.95, 1.0)):
        logged.clear()
        a, b = aa_series(rps_offset, p99_offset)
        bad = lane.aa_gate(a, b, logged.append)
        assert not bad.in_band
        void = json.loads(logged[0])
        assert void["event"] == "lane_void" and void["reason"] == "aa_gate"
    with pytest.raises(ValueError, match="7"):
        lane.aa_gate(a[:6], b[:6], logged.append)


def test_t_lane_08_no_cli_flag_waives_the_gate() -> None:
    parser = argparse.ArgumentParser()
    lane.add_parser(parser.add_subparsers())
    options = {
        option
        for action in parser._subparsers._group_actions[0].choices["lane"]._actions  # noqa: SLF001
        for option in action.option_strings
    }
    assert options  # --preflight, --report-style flags exist
    for option in options:
        assert not any(word in option for word in ("aa", "waive", "skip", "force", "ignore"))


def test_a_verdict_counts_the_engine_sheds_and_429s_of_the_cell() -> None:
    engine = series([1000.0] * 7)
    engine[2] = RunCell(1000.0, 5, 9, 10, 1000, 0, shed=2, http_429=1)
    found = lane.lane_verdict("compute", engine, {"r": series([900.0] * 7)})
    assert found.shed == 3
    assert not found.won  # FR-4: a shed engine request fails the cell


def test_t_lane_09_every_p99_rests_on_one_thousand_samples() -> None:
    assert lane.cell_seconds([5000.0, 4000.0], cap=120) == (12, False)  # floor of 12 s
    assert lane.cell_seconds([100.0, 80.0], cap=120) == (13, False)  # 1000 / 80 = 12.5 -> 13
    assert lane.cell_seconds([20.0, 50.0], cap=120) == (50, False)
    assert lane.cell_seconds([5.0, 50.0], cap=120) == (120, True)  # 200 s needed: capped, p95
    assert lane.cell_seconds([0.0], cap=120) == (120, True)
    assert lane.cell_seconds([5000.0], cap=600, floor=60) == (60, False)  # FR-11 real-model floor
    assert lane.cell_seconds([10.0], cap=600, floor=60) == (100, False)
    assert lane.cell_seconds([1.0], cap=600, floor=60) == (600, True)
    stat = lane.lane_verdict(
        "compute", series([1000.0] * 7), {"r": series([900.0] * 7)}, p95=True
    ).latency
    assert stat == "p95"
    assert verdict("compute", COMPUTE_WON, 10.0).latency == "p99"


class _Saturating:
    """A real callable that fails the way the real generator does, a given number of times."""

    def __init__(self, failures: int) -> None:
        self.failures, self.calls = failures, 0

    def __call__(self) -> str:
        self.calls += 1
        if self.calls <= self.failures:
            raise GeneratorSaturated("generator used 99% of its 1 threads (limit 85%)")
        return "round"


def test_t_lane_11_a_saturated_generator_voids_the_round_and_the_lane_stops() -> None:
    logged: list[str] = []
    assert lane.run_round(_Saturating(2), logged.append) == "round"
    voids = [json.loads(line) for line in logged]
    assert [v["reason"] for v in voids] == ["generator_saturated"] * 2
    assert all(v["event"] == "lane_void" and "lane_cell" not in v["event"] for v in voids)

    logged.clear()
    always = _Saturating(99)
    with pytest.raises(lane.LaneStopped) as stopped:
        lane.run_round(always, logged.append)
    assert (stopped.value.phase, stopped.value.exit_code) == ("measure", 1)
    assert len(logged) == lane.MAX_VOIDS == always.calls


def test_t_lane_11_the_control_generator_threads_scale_with_clients() -> None:
    assert [lane.generator_threads_for(c) for c in lane.LANE_CONCURRENCIES] == [1, 1, 2, 4, 4]


BATTERY = "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=1)\t83%; discharging\n"
AC = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=1)\t83%; charged\n"


def test_t_lane_12_a_battery_host_is_refused_before_any_measurement() -> None:
    limits = HostLimits(allow_battery=False)
    quiet = {"load1": 1.0, "cpu_busy_pct": 5.0, "thermal": "nominal"}
    with pytest.raises(HostBusy, match="power"):
        check(limits, {**quiet, "power": parse_power(BATTERY)})
    logged: list[str] = []
    assert lane.run_preflight(limits, {**quiet, "power": parse_power(BATTERY)}, logged.append) == 2
    fail = json.loads(logged[0])
    assert (fail["event"], fail["phase"]) == ("lane_fail", "preflight")
    logged.clear()
    assert lane.run_preflight(limits, {**quiet, "power": parse_power(AC)}, logged.append) == 0
    assert logged == []


def test_t_lane_02_a_failed_or_shed_engine_request_stops_the_lane_in_phase_check_shed() -> None:
    clean = {("engine", 32): cell(1000.0), ("fastapi-torch", 32): cell(900.0)}
    lane.require_zero(clean)  # does not raise
    # F2: a shed delta on the engine stops the lane, exit 1, phase check_shed
    shed = {**clean, ("engine", 128): cell(1000.0, shed=3)}
    with pytest.raises(lane.LaneStopped, match="shed") as stopped:
        lane.require_zero(shed)
    assert (stopped.value.phase, stopped.value.exit_code) == ("check_shed", 1)
    failed = {**clean, ("engine", 8): cell(1000.0, errors=1)}
    with pytest.raises(lane.LaneStopped, match="failed") as stopped:
        lane.require_zero(failed)
    assert (stopped.value.phase, stopped.value.exit_code) == ("check_shed", 1)
    # a rival's errors are flagged by `rival_failed`, they do not stop the lane (FR-2)
    lane.require_zero({**clean, ("fastapi-torch", 128): cell(100.0, errors=9)})


def test_t_lane_01_fewer_than_seven_runs_are_informational_and_never_won() -> None:
    engine, rival = series([1000.0] * 3), {"fastapi-torch": series([800.0] * 3)}
    with pytest.raises(ValueError, match="7"):
        lane.lane_verdict("compute", engine, rival)
    info = lane.lane_verdict("compute", engine, rival, informational=True)
    assert info.informational and info.meets_bar and info.won is False  # no verdict from 3 runs
    assert info.ratio_median == pytest.approx(1.25)
    full = verdict("compute", COMPUTE_WON, 10.0)
    assert full.won and full.meets_bar and not full.informational
    with pytest.raises(ValueError, match="same number"):
        lane.lane_verdict("compute", engine, {"r": series([800.0] * 2)}, informational=True)


def test_t_lane_04_the_plan_event_fields_are_allowed_and_still_closed() -> None:
    line = lane.lane_line(
        "lane_aa", workload="w2-classify-resnet18", clients=8, ratio_rps=1.0, ratio_p99=0.99,
        in_band=True,
    )  # fmt: skip
    assert json.loads(line)["clients"] == 8
    verdict_line = lane.lane_line(
        "lane_verdict", **{"class": "compute"}, workload="w2", clients=2, ratio_median=1.1,
        ratio_min=1.05, p99_ratio_median=0.9, spread=0.02, won=True,
    )  # fmt: skip
    assert json.loads(verdict_line)["class"] == "compute"
    with pytest.raises(ValueError, match="field"):
        lane.lane_line("lane_cell", path="x")


def test_t_lane_12_the_cli_takes_runs_up_to_seven_and_the_live_modes() -> None:
    parser = argparse.ArgumentParser()
    lane.add_parser(parser.add_subparsers())
    assert parser.parse_args(["lane"]).runs == lane.LANE_RUNS
    assert parser.parse_args(["lane", "--runs", "3"]).runs == 3
    for bad in ("0", "8", "x"):
        with pytest.raises(SystemExit):
            parser.parse_args(["lane", "--runs", bad])
    args = parser.parse_args(["lane", "--frozen-from", "a", "b", "--workloads", "w7,w8"])
    assert (args.frozen_from, args.workloads) == (["a", "b"], ["w7,w8"])
    assert parser.parse_args(["lane", "--control", "same"]).control == "same"
    assert parser.parse_args(["lane", "--slowed", "gross"]).slowed == "gross"
    assert parser.parse_args(["lane", "--calibrate-graded"]).calibrate_graded is True
    with pytest.raises(SystemExit):  # one live mode at a time
        parser.parse_args(["lane", "--crosscheck", "--control", "same"])
