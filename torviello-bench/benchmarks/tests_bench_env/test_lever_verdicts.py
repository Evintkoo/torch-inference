# Copyright (c) 2026 Torviello.
"""T-LEVER-*: a lever arm is judged against the plain engine in the same campaign."""

import json
from pathlib import Path

from benchlib import campaign, report

W2 = "w2-classify-resnet18"
BASE = [100.0, 101.0, 99.0, 100.5, 99.5]


def row(rps: float, p99: float) -> dict[str, float]:
    return {"rps": rps, "p50_ms": 8.0, "p95_ms": 9.0, "p99_ms": p99, "errors": 0}


def put(state: campaign.State, cid: str, workload: str, c: int, rps: list[float], p99: float):
    state.cells[campaign.cell_key(workload, cid, c)] = [row(v, p99) for v in rps]
    state.parity[f"{workload}|{cid}"] = {"verdict": "pass", "max_abs_diff": 0.0}


def scaled(factor: float) -> list[float]:
    return [v * factor for v in BASE]


def judge(state: campaign.State, arm: str = "engine-mimalloc") -> dict:
    out = report.lever_verdicts(state, [W2], [arm])
    return out["levers"][arm]


def make(arm_factor: float, arm_p99: float = 10.0, arm: str = "engine-mimalloc"):
    state = campaign.State.empty()
    for c in (1, 2):
        put(state, "engine", W2, c, BASE, 10.0)
        put(state, arm, W2, c, scaled(arm_factor), arm_p99)
    return state


def test_keep_needs_ratio_p_and_p99() -> None:
    assert judge(make(1.06))["verdict"] == "KEEP"


def test_below_the_keep_ratio_is_inconclusive() -> None:
    assert judge(make(1.01))["verdict"] == "INCONCLUSIVE"


def test_p99_worse_than_three_percent_is_not_a_keep() -> None:
    verdict = judge(make(1.06, arm_p99=10.5))
    assert verdict["verdict"] != "KEEP"


def test_regression_over_three_percent_is_revert() -> None:
    assert judge(make(0.95))["verdict"] == "REVERT"


def test_t_lever_5_parity_failure_is_rejected_whatever_the_speed() -> None:
    state = make(1.50)
    state.parity[f"{W2}|engine-mimalloc"] = {"verdict": "reject", "max_abs_diff": 1.0}
    verdict = judge(state)
    assert verdict["verdict"] == "REJECTED"
    assert "parity" in " ".join(verdict["reasons"])


def test_prep_is_kept_on_c2_and_must_meet_the_absolute_lines() -> None:
    state = campaign.State.empty()
    put(state, "engine", W2, 1, [82.0] * 5, 12.6)
    put(state, "engine", W2, 2, [115.0, 115.5, 116.0, 115.8, 115.2], 22.6)
    put(state, "engine-prep", W2, 1, [91.0] * 5, 11.0)
    put(state, "engine-prep", W2, 2, [128.0, 128.5, 129.0, 128.2, 127.9], 20.5)
    verdict = judge(state, "engine-prep")
    assert verdict["verdict"] == "KEEP"
    minimum = {m["id"]: m for m in verdict["minimum_lines"]}
    assert minimum["M1"]["line"] == 119.3 and minimum["M1"]["passed"]
    assert minimum["M2"]["line"] == 23.3 and minimum["M3-rps"]["line"] == 85.3
    assert minimum["M3-p99"]["line"] == 13.0
    assert all(s["status"] == "ACHIEVED" for s in verdict["stretch_lines"])


def test_missed_stretch_is_reported_not_achieved_and_never_lowered() -> None:
    state = campaign.State.empty()
    put(state, "engine", W2, 1, [82.0] * 5, 12.6)
    put(state, "engine", W2, 2, [115.0] * 5, 22.6)
    put(state, "engine-prep", W2, 1, [86.0] * 5, 12.0)
    put(state, "engine-prep", W2, 2, [121.0, 121.2, 120.8, 121.1, 120.9], 22.0)
    verdict = judge(state, "engine-prep")
    assert verdict["verdict"] == "KEEP"
    by_id = {s["id"]: s for s in verdict["stretch_lines"]}
    assert by_id["S1-c2-rps"]["line"] == 127.0
    assert by_id["S1-c2-rps"]["status"] == "NOT ACHIEVED"


def test_a_keep_below_the_absolute_minimum_is_not_a_keep() -> None:
    state = campaign.State.empty()
    put(state, "engine", W2, 1, [60.0] * 5, 12.6)
    put(state, "engine", W2, 2, [80.0] * 5, 22.6)
    put(state, "engine-prep", W2, 1, [64.0] * 5, 12.0)
    put(state, "engine-prep", W2, 2, [90.0, 90.1, 90.2, 89.9, 90.0], 22.0)
    verdict = judge(state, "engine-prep")
    assert verdict["verdict"] == "INCONCLUSIVE"
    assert "minimum" in " ".join(verdict["reasons"])


def test_missing_data_is_inconclusive() -> None:
    assert judge(campaign.State.empty())["verdict"] == "INCONCLUSIVE"


def test_the_write_is_idempotent_and_replaces_its_own_section(tmp_path: Path) -> None:
    result = report.lever_verdicts(make(1.06), [W2], ["engine-mimalloc"])
    (tmp_path / "summary.md").write_text("# Summary\n\nkept text\n", encoding="utf-8")
    report.write_lever_report(tmp_path, result)
    report.write_lever_report(tmp_path, result)
    text = (tmp_path / "summary.md").read_text(encoding="utf-8")
    assert text.count("## Lever verdicts") == 1 and "kept text" in text
    saved = json.loads((tmp_path / "lever-verdicts.json").read_text(encoding="utf-8"))
    assert saved["levers"]["engine-mimalloc"]["verdict"] == "KEEP"


def test_layout_is_decided_on_either_resnet_cell() -> None:
    state = campaign.State.empty()
    for c, factor in ((1, 1.06), (2, 1.00)):
        put(state, "engine", W2, c, BASE, 10.0)
        put(state, "engine-layout", W2, c, scaled(factor), 10.0)
    assert judge(state, "engine-layout")["verdict"] == "KEEP"


def test_batch_is_decided_on_c2_only_and_is_labelled_lane_b() -> None:
    state = campaign.State.empty()
    for c, factor in ((1, 1.06), (2, 1.00)):
        put(state, "engine", W2, c, BASE, 10.0)
        put(state, "engine-batch", W2, c, scaled(factor), 10.0)
    lever = judge(state, "engine-batch")
    assert lever["verdict"] == "INCONCLUSIVE" and lever["lane"] == "B"
    assert any("M7" in u and "UNMEASURED" in u for u in lever["unmeasured"])
    assert any("S3" in u and "UNMEASURED" in u for u in lever["unmeasured"])
    text = report.lever_markdown({"thresholds": report_thresholds(state), "base": "engine",
                                  "levers": {"engine-batch": lever}})  # fmt: skip
    assert "engine-batch (lane B)" in text and "M7" in text and "UNMEASURED" in text


def report_thresholds(state: campaign.State) -> dict:
    return report.lever_verdicts(state, [W2], [])["thresholds"]


def test_batch_keeps_on_c2_and_other_arms_have_no_lane() -> None:
    assert judge(make(1.06, arm="engine-batch"), "engine-batch")["verdict"] == "KEEP"
    assert "lane" not in judge(make(1.06, arm="engine-onnx"), "engine-onnx")
    assert judge(make(1.06, arm="engine-freeze"), "engine-freeze")["verdict"] == "KEEP"
    assert judge(make(0.95, arm="engine-onnx"), "engine-onnx")["verdict"] == "REVERT"
