# Copyright (c) 2026 Torviello.
"""Task 4 and Task 10: `report.md` is rendered from `lane_results.json` and `frozen.json`."""

import dataclasses
import json

from benchlib import frozen, lane, lane_report
from benchlib.lane import CellVerdict


def verdict(cls: str, ratio: float, *, won: bool, info: bool = False, shed: int = 0) -> CellVerdict:
    return CellVerdict(
        cls, ratio, ratio - 0.04, 0.9, 0.031, won, "litserve", False, "p99", won,
        info, shed,
    )  # fmt: skip


def write(tmp_path, results, values=None):
    payload = {
        w: {str(k): dataclasses.asdict(v) for k, v in per.items()} for w, per in results.items()
    }
    (tmp_path / "lane_results.json").write_text(json.dumps(payload), encoding="utf-8")
    if values:
        frozen.write_frozen(tmp_path / "frozen.json", values)


RESULTS = {
    "w2-classify-resnet18": {
        1: verdict("compute", 1.2, won=True),
        2: verdict("compute", 1.02, won=False, shed=3),
    },
    "w1-demo": {8: verdict("overhead", 7.0, won=True)},
}


def test_the_report_lists_every_cell_with_its_columns_and_the_failures(tmp_path) -> None:
    write(tmp_path, RESULTS, {"cell_seconds": {"w2/1": 20, "w2/2": 120}, "p95_cells": ["w2/2"]})
    text, code = lane_report.render(tmp_path)
    assert code == 1  # a lost cell fails the lane (Task 10)
    row = next(line for line in text.splitlines() if line.startswith("| w2-classify-resnet18 | 2 "))
    for part in ("compute", "1.0200", "0.9800", "0.9000", "0.0310", "| 3 |", "120", "p95", "LOST"):
        assert part in row
    assert "| w2-classify-resnet18 | 1 " in text and "WON" in text
    below = text.split("Cells below their class bar")[1]
    assert "w2-classify-resnet18 c=2" in below
    assert "w2-classify-resnet18 c=1" not in below


def test_an_informational_baseline_has_no_verdict_and_exits_zero(tmp_path) -> None:
    results = {"w2-x": {1: verdict("compute", 0.9, won=False, info=True)}}
    write(tmp_path, results)
    text, code = lane_report.render(tmp_path)
    assert code == 0
    assert "informational" in text and "w2-x c=1" in text.split("Cells below")[1]
    assert "WON" not in text and "LOST" not in text


def test_all_won_exits_zero_and_lists_no_cell_below_the_bar(tmp_path) -> None:
    write(tmp_path, {"w1-demo": {8: verdict("overhead", 7.0, won=True)}})
    text, code = lane_report.render(tmp_path)
    assert code == 0
    assert text.split("Cells below their class bar")[1].strip().endswith("none")


def test_a_hand_edited_frozen_file_is_refused(tmp_path) -> None:
    write(tmp_path, RESULTS, {"cell_seconds": {"w2/1": 20}})
    (tmp_path / "frozen.json").write_text('{"cell_seconds": {"w2/1": 21}}', encoding="utf-8")
    try:
        lane_report.render(tmp_path)
    except lane.LaneStopped as stopped:
        assert stopped.phase == "freeze"
    else:
        raise AssertionError("an edited frozen.json must stop the report")


def test_write_report_puts_report_md_beside_the_results(tmp_path) -> None:
    write(tmp_path, RESULTS)
    assert lane_report.write_report(tmp_path) == 1
    assert (tmp_path / "report.md").read_text(encoding="utf-8").startswith("# Throughput lane")
