# Copyright (c) 2026 Torviello.
"""What check.py writes: the measured values of catalog.toml and the report of a run."""

import datetime
import json
import re
from pathlib import Path

import onnxruntime
import rules
from PIL import Image
from rules import T_SCORE, T_SCORE_NE

CATALOG = Path(__file__).resolve().parent
UNIT = CATALOG.parent


def record(result, measured_on):
    """Writes the measured values into the entry; an unknown one is left out."""
    path = CATALOG / "catalog.toml"
    blocks = path.read_text().split("[[model]]\n")
    for number, block in enumerate(blocks):
        if f'id = "{result["id"]}"\n' not in block:
            continue
        block = re.sub(r"^(memory_bytes|speed_ms|measured_on|passed) = .*\n", "", block, flags=re.M)
        # Serve offers an entry only with `passed`, which also needs a speed.
        values = "passed = true\n" if result["passed"] and result["speed_ms"] is not None else ""
        values += f"memory_bytes = {result['memory_bytes']}\n"
        if result["speed_ms"] is not None:
            values += f"speed_ms = {result['speed_ms']}\n"
        values += f"measured_on = {json.dumps(measured_on)}\n"
        blocks[number] = block.replace("\n[model.licence]", f"{values}\n[model.licence]", 1)
    path.write_text("[[model]]\n".join(blocks))


def write(results, measured_on, args):
    folder = UNIT / "evaluations" / "reports" / f"{datetime.date.today()}-catalog"
    folder.mkdir(parents=True, exist_ok=True)
    facts = {
        "date": str(datetime.date.today()),
        "computer": measured_on,
        "t_score": T_SCORE,
        "t_score_ne": T_SCORE_NE,
        "photos_sha256": rules.photos_digest((CATALOG / "photos.txt").read_text()),
        "onnxruntime": onnxruntime.__version__,
        "pillow": Image.__version__,
        "engine_version": next(
            (r["engine_version"] for r in results if "engine_version" in r), None
        ),
        "engine_build": "release" if "release" in Path(args.engine).resolve().parts else "debug",
        "results": results,
    }
    (folder / "results.json").write_text(json.dumps(facts, indent=2) + "\n")
    lines = [
        "# Catalog check, as run",
        "",
        "Written by `check.py`; what people add belongs in README.md, which a run leaves alone.",
        "",
        f"Command: `catalog/check.py measure`. Computer: {measured_on}. "
        f"Engine build: {facts['engine_build']}.",
        f"Reference: ONNX Runtime {facts['onnxruntime']}, Pillow {facts['pillow']}. "
        f"`T_SCORE` {T_SCORE}.",
        f"Engine: {facts['engine_version']}.",
        f"With the Neural Engine on: `T_SCORE_NE` {T_SCORE_NE}; "
        "another top class passes only when the reference",
        "has it less than that behind its first.",
        "Per-photo differences and licences: [results.json](results.json).",
        "",
        "| Model | Outcome | Photos | Worst score difference | Memory (bytes) | Speed (ms) |",
        "| --- | --- | --- | --- | --- | --- |",
    ]
    for result in results:
        rows = result.get("photos", [])
        worst = max((row["worst_score_difference"] for row in rows), default="not measured")
        timed = (
            result.get("speed_ms") or f"open: {result.get('speed_not_recorded', 'not measured')}"
        )
        if since := result.get("speed_from"):
            timed = (
                f"{timed}, kept from {since['date']} (engine {since['engine_version']}): "
                f"{result['speed_not_recorded']}"
            )
        lines.append(
            f"| {result['id']} | {'passed' if result['passed'] else 'NOT passed'} | {len(rows)} "
            f"| {worst} | {result.get('memory_bytes', 'not measured')} | {timed} |"
        )
    neural = [result for result in results if "neural_engine" in result]
    if neural:
        lines += [
            "",
            "With the Neural Engine on:",
            "",
            "| Model | Outcome | Answered by | Worst score difference "
            "| First load (ms) | Next load (ms) |",
            "| --- | --- | --- | --- | --- | --- |",
        ]
    for result in neural:
        run = result["neural_engine"]
        worst = max(row["worst_score_difference"] for row in run["photos"])
        lines.append(
            f"| {result['id']} | {'passed' if run['passed'] else 'NOT passed'} | {run['backend']} "
            f"| {worst} | {run['first_load_ms']} (processor {result['load_ms']}) "
            f"| {run['second_load_ms']} |"
        )
    for result in results:
        lines += ["", f"## {result['id']}", ""]
        lines += [f"Failed: {failure}." for failure in result["failures"]] or ["Every check held."]
    (folder / "check.md").write_text("\n".join(lines) + "\n")
    return folder


def last_report():
    reports = sorted((UNIT / "evaluations" / "reports").glob("*-catalog/results.json"))
    return json.loads(reports[-1].read_text()) if reports else None
