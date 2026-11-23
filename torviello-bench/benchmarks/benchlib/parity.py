# Copyright (c) 2026 Torviello.
"""CPU parity for accelerator runs (ticket 0003, FR5, H4/F4).

Compares per-label classifier scores of a device run with the checked-in CPU
reference (``fixtures/cpu-reference.json``). The metric is the maximum absolute
difference of log-scores, i.e. of the logits up to the per-image constant that
softmax removes. The reference is a fixture, so the check shares no code with
the device path under test.

Run as a script to compare two score files; the exit status is 1 on failure.
"""

from __future__ import annotations

import argparse
import json
import math
import sys
from pathlib import Path
from typing import Any

# Frozen: fp32 outputs across devices must agree within 1e-2 in log-score.
T_PARITY = 1e-2
METRIC = "max_abs_diff_of_log_scores"
SCORE_FLOOR = 1e-12
FIXTURE = Path(__file__).resolve().parents[1] / "fixtures" / "cpu-reference.json"


def _log(value: float) -> float:
    return math.log(max(value, SCORE_FLOOR))


def compare(
    reference: dict[str, Any], observed: dict[str, Any], tolerance: float = T_PARITY
) -> dict[str, Any]:
    """Return per-case differences and a pass flag; refuses a loosened tolerance."""
    if tolerance > T_PARITY:
        raise ValueError(f"tolerance {tolerance} exceeds T_PARITY {T_PARITY}; the gate is frozen")
    seen = {case["name"]: case["scores"] for case in observed["cases"]}
    cases = []
    missing = []
    for case in reference["cases"]:
        scores = seen.get(case["name"])
        if scores is None:
            missing.append(case["name"])
            continue
        if set(scores) != set(case["scores"]):
            cases.append({"name": case["name"], "max_abs_diff": math.inf, "passed": False})
            continue
        diff = max(abs(_log(case["scores"][label]) - _log(scores[label])) for label in scores)
        cases.append({"name": case["name"], "max_abs_diff": diff, "passed": diff <= tolerance})
    worst = max((case["max_abs_diff"] for case in cases), default=math.inf)
    return {
        "metric": METRIC,
        "tolerance": tolerance,
        "max_abs_diff": worst,
        "cases": cases,
        "missing_cases": missing,
        "passed": bool(cases) and not missing and all(case["passed"] for case in cases),
    }


def load(path: Path) -> dict[str, Any]:
    return json.loads(path.read_text(encoding="utf-8"))


def collect(port: int, token: str, device: str) -> dict[str, Any]:
    """Classify the five quality images and keep every label's score."""
    import http.client  # noqa: PLC0415

    from benchlib.protocol import classify_request, make_png, quality_cases  # noqa: PLC0415

    cases = []
    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=30)
    try:
        for case in quality_cases():
            status, body = classify_request(
                connection, token, make_png(32, 32, case["color"]), top_k=len(quality_cases())
            )
            if status != 200:
                raise RuntimeError(f"parity request {case['name']} failed with {status}")
            predictions = body["data"][0]["predictions"]
            cases.append(
                {"name": case["name"], "scores": {p["label"]: p["score"] for p in predictions}}
            )
    finally:
        connection.close()
    return {"schema_version": 1, "metric": METRIC, "device": device, "cases": cases}


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--reference", type=Path, default=FIXTURE)
    parser.add_argument("--observed", type=Path, required=True)
    args = parser.parse_args(argv)
    result = compare(load(args.reference), load(args.observed))
    sys.stdout.write(json.dumps(result, indent=2, sort_keys=True) + "\n")
    return 0 if result["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
