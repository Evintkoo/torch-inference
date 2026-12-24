# Copyright (c) 2026 Torviello.
"""S1: per-stage time and forward overlap, from the engine's own debug events (no rebuild)."""

import json
import os
import random
import sys
import tempfile
from datetime import datetime
from pathlib import Path
from statistics import median

from common import append, gate, log
from s1_scaling import W, engine, measure

ARMS = {"2x2a": (2, 2, True), "2x1": (2, 1, False), "1x2": (1, 2, False)}


def events(path):
    found = []
    for line in path.read_text(errors="replace").splitlines():
        try:
            record = json.loads(line)
        except ValueError:
            continue
        fields = record.get("fields", record)
        if fields.get("event") in ("inference_timing", "prepare_done"):
            end = datetime.fromisoformat(record["timestamp"].replace("Z", "+00:00")).timestamp()
            found.append((end, fields))
    return found


def overlap(intervals):
    """Share of the time with at least one inference running in which two or more ran."""
    marks = sorted([(s, 1) for s, _ in intervals] + [(e, -1) for _, e in intervals])
    live, last, any_time, two_time = 0, None, 0.0, 0.0
    for at, step in marks:
        if live >= 1:
            any_time += at - last
        if live >= 2:
            two_time += at - last
        live, last = live + step, at
    return two_time / any_time if any_time else 0.0


def main(rounds):
    os.environ["RUST_LOG"] = "info,torviello_engine=debug"
    rng = random.Random(88)  # noqa: S311
    for index in range(rounds):
        order = [(a, p, c) for a in ARMS for p in (0, 2) for c in (1, 2)]
        rng.shuffle(order)
        for arm, prepare, clients in order:
            host = gate()
            contender, config, _ = engine(*ARMS[arm])
            contender.extra_env["TORCH_PREPARE_SLOTS"] = str(prepare)
            with tempfile.TemporaryDirectory() as directory:
                handle = contender.start(Path(directory), config, [W.model_id])
                try:
                    result, _ = measure(handle, contender, clients, 5)
                finally:
                    contender.stop(handle)
                seen = events(handle.log_path)
            seen = seen[len(seen) // 4 :]  # drop the warmup
            runs = [(t, f) for t, f in seen if f["event"] == "inference_timing"]
            prepared = [f for _, f in seen if f["event"] == "prepare_done"]
            if not runs:
                log("no events", arm, prepare, clients)
                continue
            row = {
                "round": index, "arm": arm, "prepare_slots": prepare, "clients": clients,
                "rps_with_debug_log": round(result.rps, 1), "p50_ms": round(result.p50_ms, 2),
                "run_ms": round(median(f["run_us"] for _, f in runs) / 1000, 2),
                "handoff_ms": round(median(f["wait_us"] for _, f in runs) / 1000, 3),
                "overlap_share": round(
                    overlap([(t - f["run_us"] / 1e6, t) for t, f in runs]), 3
                ),
                "decode_ms": round(median(f["decode_us"] for f in prepared) / 1000, 3)
                if prepared else None,
                "resize_ms": round(median(f["resize_us"] for f in prepared) / 1000, 3)
                if prepared else None,
                "n": len(runs), "load1": host["load1"], "busy": host["cpu_busy_pct"],
                "load1_after": os.getloadavg()[0],
            }
            append("s1-stages.jsonl", row)
            log(row)


if __name__ == "__main__":
    main(int(sys.argv[1]) if len(sys.argv) > 1 else 3)
