# Copyright (c) 2026 Torviello.
"""Pure logic of the per-process evaluation: inputs, sampling maths, mapping, workbook."""

from __future__ import annotations

import json
import struct
from pathlib import Path

import pytest

psutil = pytest.importorskip("psutil")
openpyxl = pytest.importorskip("openpyxl")

from benchlib.process_eval import inputs, mapping, sampler, workbook  # noqa: E402


def test_percentile_picks_nearest_rank_and_handles_empty() -> None:
    values = [float(v) for v in range(1, 101)]
    assert sampler.percentile(values, 0.5) == 51.0  # round(0.5 * 99) = 50 -> 51
    assert sampler.percentile(values, 0.99) == 99.0
    assert sampler.percentile([], 0.5) == 0.0


def test_measure_counts_statuses_and_iterations_on_this_process() -> None:
    labels = iter(["200", "200", "404"] * 10)
    result = sampler.measure(
        psutil.Process(), "E99", "probe", "Test", lambda: next(labels), iterations=6, warmup=3
    )
    assert result.iterations == 6
    assert sum(result.statuses.values()) == 6
    assert result.rss_peak_mib >= result.rss_before_mib > 0
    assert result.wall_ms_min <= result.wall_ms_p50 <= result.wall_ms_max


def test_image_parts_declare_an_image_media_type() -> None:
    """The engine answers 415 to an image part that is not image/* (classify/mod.rs)."""
    png, jpg = inputs.image(8, 8), inputs.image(8, 8, "JPEG")
    body, ctype = inputs.classify("m", [png, jpg])
    assert ctype.startswith("multipart/form-data; boundary=")
    assert b"Content-Type: image/png" in body
    assert b"Content-Type: image/jpeg" in body
    assert b"application/octet-stream" not in body


def test_wav_header_is_mono_16_bit_at_the_given_rate() -> None:
    data = inputs.wav(0.25, rate=44100)
    channels, rate, bits = struct.unpack("<HI", data[22:28]) + struct.unpack("<H", data[34:36])
    assert (data[:4], data[8:12], channels, rate, bits) == (b"RIFF", b"WAVE", 1, 44100, 16)
    assert struct.unpack("<I", data[40:44])[0] == int(0.25 * 44100) * 2


def test_protobuf_classify_request_encodes_fields_1_2_3() -> None:
    body, ctype = inputs.classify_protobuf("ab", [b"xyz"], top_k=3)
    assert ctype == "application/x-protobuf"
    assert body == b"\x0a\x02ab" + b"\x12\x03xyz" + b"\x18\x03"


def test_varint_spans_bytes_above_127() -> None:
    assert inputs._varint(300) == b"\xac\x02"


def test_tensor_body_matches_its_shape() -> None:
    body = json.loads(inputs.tensor("affine", [1, 3, 4])[0])
    assert body["input"]["shape"] == [1, 3, 4]
    assert len(body["input"]["data"]) == 12


def test_every_inventory_id_is_mapped_and_unknown_ids_fail() -> None:
    inventory = [{"id": f"P{index:03d}"} for index in range(1, 169)]
    annotated = mapping.annotate(inventory)
    assert all(row["measurement"] for row in annotated)
    with pytest.raises(KeyError):
        mapping.annotate([{"id": "P999"}])


def test_workbook_lookups_reference_the_evaluation_rows(tmp_path: Path) -> None:
    result = sampler.ProcessResult(
        "E01", "start", "Lifecycle", 1, 5.0, 5.0, 5.0, 5.0, 5.0, 5.0, 1.0, 20.0,
        10.0, 12.0, 11.0, 2.0, {"ok": 1}, 1.0,
    )  # fmt: skip
    results = {"meta": {"summary_rows": [("k", "v")]}, "processes": [result.row()], "stages": []}
    (tmp_path / "r.json").write_text(json.dumps(results))
    inventory = [
        {
            "id": "P001",
            "area": "Startup",
            "process": "start",
            "eval_id": "E01",
            "measurement": "Direct",
        }
    ]
    (tmp_path / "i.json").write_text(json.dumps(inventory))
    workbook.build(tmp_path / "r.json", tmp_path / "i.json", tmp_path / "w.xlsx")
    book = openpyxl.load_workbook(tmp_path / "w.xlsx")
    assert book.sheetnames == ["Summary", "Inventory", "Evaluation", "Stages"]
    assert book["Evaluation"]["A2"].value == "E01"
    lookup = book["Inventory"]["J2"].value
    assert "INDEX(Evaluation!" in lookup and "MATCH(H2,Evaluation!$A$2:$A$2,0)" in lookup


def test_markdown_carries_every_row_and_escapes_pipes() -> None:
    from benchlib.process_eval import markdown

    result = sampler.ProcessResult(
        "E01", "a|b", "Lifecycle", 1, 4.0, 5.0, 5.0, 5.0, 5.0, 5.0, 1.0, 20.0,
        10.0, 12.0, 11.0, 2.0, {"200": 3}, 1.0, notes="note",
    )  # fmt: skip
    stage = {"eval_id": "E01", "route": "/x", "samples": 2, "wall_ms_p50": 5.0,
             "prepare_us_p50": 1000.0, "wait_us_p50": None, "run_us_p50": 2000.0, "run_us_p95": 2500.0}  # fmt: skip
    results = {
        "meta": {"summary_rows": [("k", "v")]},
        "processes": [result.row()],
        "stages": [stage],
    }
    inventory = [
        {"id": "P001", "area": "S", "process": "p", "description": "d", "source": "x.rs:1",
         "feature_gate": "none", "eval_id": "E01", "measurement": "Direct"},
        {"id": "P002", "area": "S", "process": "q", "description": "d", "source": "y.rs:2",
         "feature_gate": "none", "eval_id": "", "measurement": "Unwired"},
    ]  # fmt: skip
    text = markdown.render(results, inventory)
    assert "a\\|b" in text and "200 ×3" in text
    assert "| 250.0 |" in text  # ops/s = 1000 / mean 4.0
    assert "| 2.000 |" in text  # outside stages = 5.0 - (1000 + 2000) / 1000
    assert "| P001 |" in text and "| P002 |" in text
    assert "- **E01** — note" in text


def _scaling_fixture() -> dict:
    def conc(clients: int, rps: float) -> dict:
        return {"eval_id": "E30", "name": "live", "clients": clients, "rps": rps, "p50_ms": 1.0, "p95_ms": 1.0,
                "p99_ms": 1.0, "ok": 10, "errors": 0, "engine_cores": 1.0, "cpu_ms_per_request": 0.1,
                "rss_peak_mib": 50.0, "rss_delta_mib": 0.0, "generator_busy": 0.1, "load_avg_1m": 1.0, "notes": ""}  # fmt: skip

    def size(value: float, cpu: float) -> dict:
        return {"sweep": "audio", "name": f"{value} s", "size": value, "unit": "seconds", "body_bytes": 10,
                "iterations": 5, "wall_ms_p50": cpu, "wall_ms_p95": cpu, "cpu_ms_per_op": cpu, "cpu_util_pct": 50.0,
                "rss_peak_mib": 50.0, "rss_delta_mib": 0.0, "statuses": {"200": 5}}  # fmt: skip

    return {"meta": {"warmup_s": 1, "measure_s": 4}, "concurrency": [conc(1, 100.0), conc(4, 300.0)],
            "input_size": [size(1, 2.0), size(4, 8.0)]}  # fmt: skip


def test_scaling_markdown_derives_speedup_efficiency_and_exponent() -> None:
    from benchlib.process_eval import markdown

    text = "\n".join(markdown.scaling_sections(_scaling_fixture()))
    assert "| 3.00 | 75 |" in text  # 300 / 100 req/s at 4 clients
    assert "| 4.00 | 4.00 | 4.00 | 1.00 |" in text  # CPU grew as size: exponent 1


def test_scaling_sheets_reference_the_one_client_row_and_first_step(tmp_path: Path) -> None:
    result = sampler.ProcessResult(
        "E01", "start", "Lifecycle", 1, 5.0, 5.0, 5.0, 5.0, 5.0, 5.0, 1.0, 20.0,
        10.0, 12.0, 11.0, 2.0, {"ok": 1}, 1.0,
    )  # fmt: skip
    (tmp_path / "r.json").write_text(
        json.dumps({"meta": {"summary_rows": []}, "processes": [result.row()], "stages": []})
    )
    (tmp_path / "i.json").write_text(json.dumps([]))
    scaling = _scaling_fixture()
    scaling["concurrency"][1] |= {"valid": False, "statuses": {"200": 8, "429": 2}}
    (tmp_path / "s.json").write_text(json.dumps(scaling))
    workbook.build(
        tmp_path / "r.json", tmp_path / "i.json", tmp_path / "w.xlsx", tmp_path / "s.json"
    )
    book = openpyxl.load_workbook(tmp_path / "w.xlsx")
    sheet = book["Scaling - concurrency"]
    headers = [cell.value for cell in sheet[1]]
    valid = openpyxl.utils.get_column_letter(headers.index("Valid (host load within limit)") + 1)
    assert sheet[f"{valid}2"].value == "yes" and sheet[f"{valid}3"].value == "no"
    assert sheet.cell(row=3, column=headers.index("Status codes") + 1).value == "200x8, 429x2"
    speedup = sheet.cell(row=3, column=headers.index("Speedup vs 1 client") + 1).value
    # An invalid level gets no speedup, and only a valid 1-client row can be the base.
    assert f'IF({valid}3<>"yes",""' in speedup
    assert f'SUMIFS($D$2:$D$3,$A$2:$A$3,A3,$C$2:$C$3,1,${valid}$2:${valid}$3,"yes")' in speedup
    assert book["Scaling - input size"]["O3"].value.count("MATCH(A3,$A$2:$A$3,0)") == 2


def test_markdown_lists_each_chart_as_its_own_paragraph() -> None:
    from benchlib.process_eval import markdown

    results = {"meta": {"summary_rows": []}, "processes": [], "stages": []}
    text = markdown.render(results, [], None, ["01-wall-time.png", "05-scaling-throughput.png"])
    assert (
        "![wall time](media/01-wall-time.png)\n\n![scaling throughput](media/05-scaling-throughput.png)\n"
        in text
    )


def test_charts_render_png_and_svg_for_every_figure(tmp_path: Path) -> None:
    pytest.importorskip("matplotlib")
    from benchlib.process_eval import charts

    def result(pid: str, wall: float) -> dict:
        return sampler.ProcessResult(pid, pid, "A", 1, wall, wall, wall, wall, wall, wall, wall / 2, 50.0,
                                     10.0, 12.0, 11.0, 2.0, {"200": 1}, 1.0).row()  # fmt: skip

    processes = [result(pid, wall) for pid, wall in (("E01", 290.0), ("E03", 117.0), ("E10", 1.4),
                                                     ("E16", 231.0), ("E20", 0.5), ("E27", 217.0))]  # fmt: skip
    stage = {"eval_id": "E01", "route": "/x", "samples": 2, "wall_ms_p50": 5.0,
             "prepare_us_p50": 1000.0, "wait_us_p50": 3.0, "run_us_p50": 2000.0, "run_us_p95": 2500.0}  # fmt: skip
    (tmp_path / "results.json").write_text(
        json.dumps({"meta": {}, "processes": processes, "stages": [stage]})
    )
    scaling = _scaling_fixture() | {"meta": {"load_avg_at_start": [3.0, 3.0, 3.0]}}
    scaling["concurrency"][1]["valid"] = False  # the hollow-marker branch is drawn too
    (tmp_path / "scaling.json").write_text(json.dumps(scaling))
    written = charts.build(tmp_path)
    assert len(written) == 18  # 9 figures x (png, svg)
    assert all((tmp_path / "media" / name).stat().st_size > 1000 for name in written)


def test_host_gate_refuses_above_limit(tmp_path: Path) -> None:
    """T-GATE-01 (F1): a load limit no host can meet refuses before any engine starts; exit code 3."""
    from benchlib import hostgate
    from benchlib.process_eval import run, scaling

    with pytest.raises(hostgate.HostBusy):
        hostgate.check(hostgate.HostLimits(max_load1=-1.0))
    for module in (scaling, run):
        out = tmp_path / module.__name__.rsplit(".", 1)[-1]
        code = module.main(
            ["--binary", str(tmp_path / "no-such-engine"), "--out", str(out), "--max-load", "-1"]
        )
        assert code == 3
        assert not out.exists()  # nothing measured, nothing written


def test_scaling_level_keeps_status_histogram() -> None:
    """T-GATE-02: every status code oha saw is kept per level, 2xx and not."""
    from benchlib.loadgen import parse_oha
    from benchlib.process_eval import scaling

    report = {"summary": {"requestsPerSec": 10.0}, "latencyPercentiles": {"p50": 0.001, "p95": 0.002, "p99": 0.003},
              "statusCodeDistribution": {"200": 31, "429": 4}, "errorDistribution": {}}  # fmt: skip
    assert scaling.statuses_of(report) == {"200": 31, "429": 4}
    assert parse_oha(report).errors == 4  # the shared parser still counts them as failures


def test_level_verdict_fields_cannot_be_passed_by_position() -> None:
    """T-GATE-04: the sweep once passed statuses, valid and foreign cores by position after a field
    was inserted, so `valid` held 1.32 and `statuses` held True (found in the baseline sweep).
    The three verdict fields are keyword-only, and a row built by keyword keeps them in place."""
    from benchlib.process_eval import scaling

    measured = (
        "E30",
        "GET /health/live",
        1,
        10.0,
        0.1,
        0.2,
        0.3,
        40,
        0,
        0.5,
        0.02,
        300.0,
        0.0,
        0.3,
        4.0,
        "",
    )
    with pytest.raises(TypeError):
        scaling.ConcurrencyRow(*measured, {"200": 40}, True, 1.32)  # type: ignore[misc]
    row = scaling.ConcurrencyRow(*measured, statuses={"200": 40}, valid=False, foreign_cores=1.32)
    assert (row.statuses, row.valid, row.foreign_cores) == ({"200": 40}, False, 1.32)


def test_level_marked_invalid_when_other_processes_use_the_cpu() -> None:
    """T-GATE-03: interference is CPU used by processes other than the engine and the load generator.

    The sweep's own work must not count: at 32 clients the engine and oha alone push the
    1-minute load past 20 on 10 cores, which is not interference (found by the first real run).
    """
    from benchlib.process_eval import scaling

    # 9.5 cores busy system-wide, all of it the engine (6.0) and oha (3.0): 0.5 foreign, valid.
    assert scaling.foreign_cores(
        busy_s=9.5 * 4, engine_s=6.0 * 4, generator_s=3.0 * 4, window_s=4.0
    ) == pytest.approx(0.5)
    assert scaling.classify_level(foreign=0.5, limit=2.0).valid is True
    # 3.5 cores of other work during the window: invalid, kept with a note.
    verdict = scaling.classify_level(foreign=3.5, limit=2.0)
    assert verdict.valid is False and "other processes used 3.5 cores > 2.0" in verdict.note
    # Accounting noise never makes a negative share.
    assert scaling.foreign_cores(busy_s=1.0, engine_s=1.0, generator_s=0.5, window_s=1.0) == 0.0


def test_system_busy_seconds_reads_this_host() -> None:
    import time

    from benchlib.process_eval import scaling

    first = scaling.system_busy_seconds()
    deadline = (
        time.process_time() + 0.3
    )  # 0.3 s of CPU on this process, well above the counters' tick
    while time.process_time() < deadline:
        pass
    assert scaling.system_busy_seconds() - first >= 0.2


def test_invalid_levels_are_left_out_of_speedup() -> None:
    from benchlib.process_eval import markdown

    data = _scaling_fixture()
    data["concurrency"][1] |= {"valid": False, "statuses": {"200": 10}}
    text = "\n".join(markdown.scaling_sections(data))
    row = next(line for line in text.splitlines() if line.startswith("| E30 | live | 4 |"))
    assert row.count("—") >= 2 and "invalid" in row


def _run(tmp: Path, name: str, values: dict[str, tuple[float, float]]) -> Path:
    path = tmp / name
    path.mkdir()
    processes = [
        {"process_id": pid, "name": pid, "wall_ms_p50": w, "cpu_ms_per_op": c}
        for pid, (w, c) in values.items()
    ]
    (path / "results.json").write_text(json.dumps({"meta": {}, "processes": processes}))
    return path


def test_band_is_twice_the_a_a_spread_with_a_five_percent_floor(tmp_path: Path) -> None:
    from benchlib.process_eval import compare

    a = compare.rows(_run(tmp_path, "a", {"E1": (10.0, 1.0), "E2": (10.0, 1.0)}))
    b = compare.rows(_run(tmp_path, "b", {"E1": (11.0, 1.0), "E2": (10.1, 1.0)}))
    frozen = compare.band(a, b)
    assert frozen["E1"]["wall_ms_p50"]["band"] == pytest.approx(2 * 1.0 / 10.5)
    assert frozen["E2"]["wall_ms_p50"]["band"] == 0.05  # 2 x 1% is under the floor
    assert frozen["E1"]["cpu_ms_per_op"]["mean"] == 1.0


def test_verdict_flags_only_rows_beyond_their_band_and_missing_rows(tmp_path: Path) -> None:
    from benchlib.process_eval import compare

    a = compare.rows(_run(tmp_path, "a", {"E1": (10.0, 1.0), "E2": (10.0, 1.0), "E3": (1.0, 1.0)}))
    frozen = compare.band(a, a)  # zero spread: the 5% floor applies
    after = compare.rows(_run(tmp_path, "after", {"E1": (10.4, 0.5), "E2": (10.6, 1.0)}))
    result = {(r["process_id"], r["metric"]): r for r in compare.verdict(frozen, [after])}
    assert not result[("E1", "wall_ms_p50")]["regressed"]  # +4% inside 5%
    assert result[("E2", "wall_ms_p50")]["regressed"]  # +6% beyond 5%
    assert (
        not result[("E1", "cpu_ms_per_op")]["regressed"]
        and result[("E1", "cpu_ms_per_op")]["ratio"] == 0.5
    )
    assert (
        result[("E3", "wall_ms_p50")]["regressed"]
        and result[("E3", "wall_ms_p50")]["after"] is None
    )


def test_interleaved_claims_only_separated_rows_and_flags_separated_regressions(
    tmp_path: Path,
) -> None:
    """H9 (interleaved): a row is faster or slower only when every new run is beyond every old run;
    a regression is a separated slowdown of more than 5% on the medians."""
    from benchlib.process_eval import compare

    old = [_run(tmp_path, f"old-{i}", {"E1": (10.0 + i, 1.0), "E2": (10.0, 1.0 + i / 10), "E3": (1.0, 1.0)})
           for i in range(3)]  # fmt: skip
    new = [_run(tmp_path, f"new-{i}", {"E1": (5.0 + i, 1.0), "E2": (10.0, 1.5 + i / 10), "E3": (1.0 + i, 1.0)})
           for i in range(3)]  # fmt: skip
    result = {(r["process_id"], r["metric"]): r
              for r in compare.interleaved([compare.rows(p) for p in old], [compare.rows(p) for p in new])}  # fmt: skip
    e1 = result[("E1", "wall_ms_p50")]
    assert (e1["old_median"], e1["new_median"], e1["ratio"]) == (
        11.0,
        6.0,
        pytest.approx(6.0 / 11.0),
    )
    assert e1["outcome"] == "faster" and not e1["regressed"]
    e2 = result[("E2", "cpu_ms_per_op")]  # new 1.5..1.7 vs old 1.0..1.2: separated, +45%
    assert e2["outcome"] == "slower" and e2["regressed"]
    e3 = result[("E3", "wall_ms_p50")]  # new 1..3 overlaps old 1: no claim either way
    assert e3["outcome"] == "overlap" and not e3["regressed"]
    out = tmp_path / "interleaved.json"
    args = ["interleaved", str(out), "--old", *map(str, old), "--new", *map(str, new)]
    assert compare.main(args) == 1  # E2 regressed
    assert json.loads(out.read_text())[0]["process_id"] == "E1"


def test_compare_charts_draw_both_binaries_and_mark_each_outcome(tmp_path: Path) -> None:
    pytest.importorskip("matplotlib")
    from benchlib.process_eval import compare_charts

    def result(pid: str, wall: float) -> dict:
        return sampler.ProcessResult(pid, pid, "A", 1, wall, wall, wall, wall, wall, wall, wall / 2, 50.0,
                                     10.0, 12.0, 11.0, 2.0, {"200": 1}, 1.0).row()  # fmt: skip

    stage = {"eval_id": "E01", "route": "/x", "samples": 2, "wall_ms_p50": 5.0,
             "prepare_us_p50": 1000.0, "wait_us_p50": 3.0, "run_us_p50": 2000.0, "run_us_p95": 2500.0}  # fmt: skip
    # E16 faster in every run, E10 slower in every run, E01 overlapping.
    for side, runs in (
        ("old", ((100.0, 1.0, 290.0), (101.0, 1.1, 300.0))),
        ("new", ((30.0, 3.0, 295.0), (31.0, 3.1, 289.0))),
    ):
        for index, (e16, e10, e01) in enumerate(runs, 1):
            run = tmp_path / "after" / f"{side}-{index}"
            run.mkdir(parents=True)
            rows = [result("E16", e16), result("E10", e10), result("E01", e01), result("E03", 117.0),
                    result("E20", 0.5), result("E27", 217.0)]  # fmt: skip
            (run / "results.json").write_text(
                json.dumps({"meta": {}, "processes": rows, "stages": [stage]})
            )
    for side in ("old", "new"):
        (tmp_path / "after" / f"scaling-{side}").mkdir()
        scaling = _scaling_fixture() | {"meta": {"load_avg_at_start": [3.0, 3.0, 3.0]}}
        (tmp_path / "after" / f"scaling-{side}" / "scaling.json").write_text(json.dumps(scaling))
    written = compare_charts.build(tmp_path)
    assert len(written) == 20  # 10 figures x (png, svg)
    assert all((tmp_path / "media" / name).stat().st_size > 1000 for name in written)
    assert compare_charts._mark("faster", 0.3) == ("faster -70%", compare_charts.GOOD)
    assert compare_charts._mark("slower", 3.0) == ("SLOWER +200%", compare_charts.BAD)
    assert compare_charts._mark("overlap", 1.01)[1] == compare_charts.TEXT_2
    assert compare_charts._trend([1.2, 1.3], higher_is_better=True)[1] == compare_charts.GOOD
    assert compare_charts._trend([1.2, 0.8], higher_is_better=True)[1] == compare_charts.TEXT_2


def test_compare_report_lists_every_process_with_its_outcome_and_keeps_the_head(
    tmp_path: Path,
) -> None:
    from benchlib.process_eval import compare_report

    def result(pid: str, wall: float, status: str = "200") -> dict:
        return sampler.ProcessResult(pid, f"name {pid}", "Area", 1, wall, wall, wall, wall, wall, wall, wall / 2,
                                     50.0, 10.0, 12.0, 11.0, 2.0, {status: 1}, 1.0).row()  # fmt: skip

    # E16 faster in every run, E10 slower in every run, E01 overlapping; E75 changes status.
    runs = {
        "old": ((100.0, 1.0, 290.0), (101.0, 1.1, 300.0)),
        "new": ((30.0, 3.0, 295.0), (31.0, 3.1, 289.0)),
    }
    for side, values in runs.items():
        for index, (e16, e10, e01) in enumerate(values, 1):
            run = tmp_path / "after" / f"{side}-{index}"
            run.mkdir(parents=True)
            rows = [result("E16", e16), result("E10", e10), result("E01", e01),
                    result("E75", 0.1, "401" if side == "old" else "204")]  # fmt: skip
            meta = {"binary_sha256": f"{side}cafe00", "load_avg_at_start": [3.0, 3.0, 3.0]}
            (run / "results.json").write_text(
                json.dumps({"meta": meta, "processes": rows, "stages": []})
            )
    text = compare_report.render(tmp_path, "Results", "## Weak points\n\n| W1 | fixed |")
    assert text.startswith("# Results\n\n## Weak points\n")
    assert "| E16 | name E16 | 100 → 30.5 | -70% |" in text and "**faster** / **faster**" in text
    assert "| E10 | name E10 |" in text and "**SLOWER** / **SLOWER**" in text
    assert "overlap / overlap" in text
    assert "401 ×1 → **204 ×1**" in text
    assert "`oldcafe0`" in text and "`newcafe0`" in text
    assert "Wall: 1 faster, 1 slower, 2 overlap." in text
    assert "## Charts" not in text  # no media folder, so no broken image links


def test_typical_picks_the_run_nearest_the_per_row_median(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """The presented run is the one with the smallest median |log(value / median of runs)| over rows and metrics."""
    from benchlib.process_eval import compare

    runs = [
        _run(tmp_path, "new-1", {"E1": (12.0, 2.0), "E2": (5.0, 1.0)}),  # high on E1
        _run(tmp_path, "new-2", {"E1": (10.0, 1.5), "E2": (4.0, 0.9)}),  # the median on every row
        _run(tmp_path, "new-3", {"E1": (8.0, 1.0), "E2": (3.0, 0.5)}),
    ]  # low everywhere
    assert compare.typical([compare.rows(p) for p in runs]) == 1
    assert compare.main(["typical", *map(str, runs)]) == 0
    assert capsys.readouterr().out.strip() == str(runs[1])


def test_chart_04_stages_use_the_median_of_every_run_and_keep_each_wall() -> None:
    from benchlib.process_eval import compare_charts

    runs = [
        [
            {
                "eval_id": "E50",
                "route": "/classify",
                "wall_ms_p50": w,
                "prepare_us_p50": 5.0,
                "wait_us_p50": 3.0,
                "run_us_p50": r,
            }
        ]
        for w, r in ((0.15, 16.0), (0.30, 20.0), (0.18, 18.0))
    ]
    (row,) = compare_charts._median_stages(runs)
    assert row["wall_ms_p50"] == 0.18 and row["run_us_p50"] == 18.0
    assert row["walls"] == [0.15, 0.30, 0.18]
