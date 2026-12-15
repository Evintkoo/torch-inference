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
    inventory = [{"id": "P001", "area": "Startup", "process": "start", "eval_id": "E01", "measurement": "Direct"}]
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
    results = {"meta": {"summary_rows": [("k", "v")]}, "processes": [result.row()], "stages": [stage]}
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
