#!/usr/bin/env -S uv run --script
# Copyright (c) 2026 Torviello.
# /// script
# requires-python = ">=3.11,<3.15"
# dependencies = ["numpy", "onnxruntime", "pillow"]
# ///
"""Checks every catalog model through the real Serve and engine (FR-8).

`check.py measure` compares the engine's answers with ONNX Runtime given the
maker's preparation of the same photo, and measures memory and speed.
`check.py release` fails unless every entry is checked and measured.
"""

import argparse
import datetime
import hashlib
import json
import os
import platform
import re
import shutil
import socket
import statistics
import subprocess
import sys
import tempfile
import time
import tomllib
import urllib.request
from pathlib import Path

import numpy as np
import onnxruntime
from PIL import Image

CATALOG = Path(__file__).resolve().parent
UNIT = CATALOG.parent
ROOT = UNIT.parent
T_SCORE = 0.02  # absolute, on probabilities
PHOTOS_NEEDED = 20
CALM_LOAD = 5.0  # load1 above this makes a time unfit to record
CONFIDENCE = 0.25  # the engine's default for detections
SAME_BOX = 0.9  # intersection over union of two boxes of one object
TIMED_REQUESTS = 30
LABELS = {"imagenet-1k": "imagenet-1k.txt", "coco-80": "coco-80.txt"}
FILTERS = {"bicubic": Image.Resampling.BICUBIC, "triangle": Image.Resampling.BILINEAR}


def say(text):
    sys.stdout.write(text + "\n")
    sys.stdout.flush()


def entries():
    return tomllib.loads((CATALOG / "catalog.toml").read_text())["model"]


def photos():
    lines = (CATALOG / "photos.txt").read_text().splitlines()
    listed = [line.split("\t") for line in lines if line and not line.startswith("#")]
    found = [(ROOT / path, licence) for path, licence in listed]
    digests = {hashlib.sha256(path.read_bytes()).hexdigest() for path, _ in found}
    if len(digests) != len(found):
        sys.exit("a photo is listed twice")
    return found


def model_file(entry, folder):
    """The model's file, fetched from the pinned address when it is missing."""
    (file,) = entry["files"]
    path = folder / entry["id"] / "model.onnx"
    if not path.is_file():
        url = f"https://huggingface.co/{entry['repository']}/resolve/{entry['revision']}/{file['path']}"
        path.parent.mkdir(parents=True, exist_ok=True)
        say(f"fetching {url}")
        part = path.with_suffix(".part")
        with urllib.request.urlopen(url, timeout=600) as answer, part.open("wb") as out:
            shutil.copyfileobj(answer, out)
        part.replace(path)
    with path.open("rb") as content:
        digest = hashlib.file_digest(content, "sha256").hexdigest()
    if digest != file["sha256"] or path.stat().st_size != file["size_bytes"]:
        raise ValueError(f"{path.name} did not match the catalog")
    return path


def prepared(entry, photo):
    """The maker's preparation of one photo, as the model reads it."""
    wanted = entry["input"]
    side, shorter = wanted["size"], wanted.get("resize_shorter", 0)
    picture = Image.open(photo).convert("RGB")
    how = FILTERS[wanted["resize_filter"]]
    if shorter:
        width, height = picture.size
        long = int(shorter * max(width, height) / min(width, height))
        size = (shorter, long) if width <= height else (long, shorter)
        picture = picture.resize(size, how)
        left, top = (size[0] - side) // 2, (size[1] - side) // 2
        picture = picture.crop((left, top, left + side, top + side))
    else:
        picture = picture.resize((side, side), how)
    values = np.asarray(picture, dtype=np.float32) / 255.0
    if wanted.get("image_mean"):
        values = (values - wanted["image_mean"]) / wanted["image_std"]
    return values.transpose(2, 0, 1)[None].astype(np.float32)


def overlap(a, b):
    width = min(a["x"] + a["width"], b["x"] + b["width"]) - max(a["x"], b["x"])
    height = min(a["y"] + a["height"], b["y"] + b["height"]) - max(a["y"], b["y"])
    both = max(width, 0) * max(height, 0)
    either = a["width"] * a["height"] + b["width"] * b["height"] - both
    return both / either if either > 0 else 0.0


def reference_boxes(logits, boxes, size, labels):
    """One box per query with its best class, in the photo's pixels."""
    scores = 1.0 / (1.0 + np.exp(-logits))
    found = []
    for row, box in zip(scores, boxes):
        best = int(row.argmax())
        if row[best] < CONFIDENCE:
            continue
        cx, cy, w, h = (float(v) for v in box)
        x1, y1 = max((cx - w / 2) * size[0], 0), max((cy - h / 2) * size[1], 0)
        x2, y2 = min((cx + w / 2) * size[0], size[0]), min((cy + h / 2) * size[1], size[1])
        if x2 > x1 and y2 > y1:
            where = {"x": x1, "y": y1, "width": x2 - x1, "height": y2 - y1}
            found.append({"label": labels[best], "confidence": float(row[best]), "box": where})
    return found


def unmatched(those, others):
    """Objects of `those`, clearly above the threshold, that `others` lack."""
    missing = []
    for one in those:
        if one["confidence"] < CONFIDENCE + T_SCORE:
            continue
        same = [
            other for other in others
            if other["label"] == one["label"]
            and overlap(one["box"], other["box"]) >= SAME_BOX
            and abs(other["confidence"] - one["confidence"]) <= T_SCORE
        ]
        if not same:
            missing.append(f"{one['label']} {one['confidence']:.3f}")
    return missing


def compare(entry, session, labels, photo, answer):
    """(worst score difference, what is wrong or None) for one photo."""
    inputs = {session.get_inputs()[0].name: prepared(entry, photo)}
    names = [output.name for output in session.get_outputs()]
    outputs = dict(zip(names, session.run(None, inputs)))
    if entry["task"] == "classification":
        logits = outputs[names[0]][0].astype(np.float64)
        shares = np.exp(logits - logits.max())
        shares /= shares.sum()
        said = answer["data"][0]["predictions"]
        worst = max(abs(p["score"] - shares[labels.index(p["label"])]) for p in said)
        top = labels[int(shares.argmax())]
        if said[0]["label"] != top:
            return worst, f"top class {said[0]['label']!r}, reference {top!r}"
        difference = abs(said[0]["score"] - shares.max())
        return worst, None if difference <= T_SCORE else f"top score off by {difference:.4f}"
    with Image.open(photo) as picture:
        size = picture.size
    expected = reference_boxes(outputs["logits"][0], outputs["pred_boxes"][0], size, labels)
    said = answer["data"]["detections"]
    wrong = unmatched(expected, said) + unmatched(said, expected)
    worst = max(
        (
            min(abs(o["confidence"] - e["confidence"]) for o in said if o["label"] == e["label"])
            for e in expected if any(o["label"] == e["label"] for o in said)
        ),
        default=0.0,
    )
    return worst, f"objects that differ: {', '.join(wrong)}" if wrong else None


class Serve:
    """A Serve of its own with one catalog model already downloaded."""

    def __init__(self, args, entry, file):
        self.data = Path(tempfile.mkdtemp(prefix="catalog-check-"))
        folder = self.data / "models" / entry["id"]
        folder.mkdir(parents=True)
        shutil.copyfile(file, folder / "asset.bin")
        manifest = {"model_id": entry["id"], "digest": f"sha256:{entry['files'][0]['sha256']}",
                    "size_bytes": file.stat().st_size, "activated_at": 0}
        (folder / "manifest.json").write_text(json.dumps(manifest))
        with socket.socket() as free:
            free.bind(("127.0.0.1", 0))
            port = free.getsockname()[1]
        command = [args.serve, "--no-open", "--data-dir", self.data, "--port", str(port),
                   "--engine", args.engine]
        self.process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        said = self.process.stdout.readline()
        port = re.search(r"127\.0\.0\.1:(\d+)/", said)
        if not port:
            self.close()
            sys.exit("Serve did not start")
        self.url = f"http://127.0.0.1:{port[1]}"
        until = time.time() + 120
        while json.loads(self.call("/api/status"))["engine"]["state"] != "running":
            if time.time() > until:
                self.close()
                sys.exit("the engine did not start")
            time.sleep(0.1)

    def call(self, path, body=None, kind=None):
        headers = {"content-type": kind} if kind else {}
        request = urllib.request.Request(self.url + path, data=body, headers=headers,
                                         method="GET" if body is None else "POST")
        with urllib.request.urlopen(request, timeout=600) as answer:
            return answer.read()

    def ask(self, entry, photo):
        route, field = ("classify", "images") if entry["task"] == "classification" else ("detect", "image")
        body = (
            f'--part\r\ncontent-disposition: form-data; name="model_id"\r\n\r\n{entry["id"]}\r\n'
            f'--part\r\ncontent-disposition: form-data; name="{field}"; filename="a.jpg"\r\n'
            "content-type: image/jpeg\r\n\r\n"
        ).encode() + photo.read_bytes() + b"\r\n--part--\r\n"
        return json.loads(self.call(f"/engine/{route}", body, "multipart/form-data; boundary=part"))

    def engine_memory(self):
        lines = (self.data / "serve.log").read_text().splitlines()
        pid = [json.loads(line) for line in lines if '"engine_started"' in line][-1]["pid"]
        kilobytes = subprocess.check_output(["ps", "-o", "rss=", "-p", str(pid)], text=True)
        return int(kilobytes) * 1024

    def close(self):
        self.process.terminate()
        self.process.wait(timeout=30)
        shutil.rmtree(self.data, ignore_errors=True)


def calm(wait_minutes):
    until = time.time() + wait_minutes * 60
    while os.getloadavg()[0] > CALM_LOAD:
        if time.time() >= until:
            return False
        time.sleep(10)
    return True


def speed(serve, entry, photo, args):
    """The median time in ms of one answer, or why it is not recorded."""
    if "release" not in Path(args.engine).resolve().parts:
        return None, "not a release build of the engine"
    if not calm(args.wait_minutes):
        return None, f"load stayed above {CALM_LOAD} (now {os.getloadavg()[0]:.1f})"
    times = [serve.ask(entry, photo)["meta"]["latency_ms"] for _ in range(TIMED_REQUESTS)]
    if os.getloadavg()[0] > CALM_LOAD:
        return None, f"load rose to {os.getloadavg()[0]:.1f} while measuring"
    return round(statistics.median(times), 1), None


def computer():
    def asked(*command):
        return subprocess.check_output(command, text=True).strip()

    if sys.platform == "darwin":
        chip = asked("sysctl", "-n", "machdep.cpu.brand_string")
        memory = int(asked("sysctl", "-n", "hw.memsize")) // 2**30
        return f"{chip}, {memory} GB, macOS {platform.mac_ver()[0]}"
    return f"{platform.machine()}, {platform.system()} {platform.release()}"


def check(entry, args, listed):
    labels = (CATALOG / "labels" / LABELS[entry["labels"]]).read_text().splitlines()
    file = model_file(entry, args.models)
    session = onnxruntime.InferenceSession(str(file), providers=["CPUExecutionProvider"])
    serve = Serve(args, entry, file)
    try:
        before = serve.engine_memory()
        serve.call(f"/engine/models/{entry['id']}/load", b"")
        first = serve.ask(entry, listed[0][0])
        memory = serve.engine_memory() - before
        rows = []
        for number, (photo, licence) in enumerate(listed):
            answer = first if number == 0 else serve.ask(entry, photo)
            worst, wrong = compare(entry, session, labels, photo, answer)
            rows.append({"photo": str(photo.relative_to(ROOT)), "licence": licence,
                         "worst_score_difference": round(float(worst), 5), "wrong": wrong})
        speed_ms, unrecorded = speed(serve, entry, listed[0][0], args)
    finally:
        serve.close()
    failures = [f"{row['photo']}: {row['wrong']}" for row in rows if row["wrong"]]
    if len(listed) < PHOTOS_NEEDED:
        failures.append(f"only {len(listed)} photos, {PHOTOS_NEEDED} are needed")
    return {"id": entry["id"], "passed": not failures, "failures": failures, "photos": rows,
            "memory_bytes": memory, "speed_ms": speed_ms, "speed_not_recorded": unrecorded}


def record(result, measured_on):
    """Writes the measured values into the entry; an unknown one is left out."""
    path = CATALOG / "catalog.toml"
    blocks = path.read_text().split("[[model]]\n")
    for number, block in enumerate(blocks):
        if f'id = "{result["id"]}"\n' not in block:
            continue
        block = re.sub(r"^(memory_bytes|speed_ms|measured_on) = .*\n", "", block, flags=re.M)
        values = f"memory_bytes = {result['memory_bytes']}\n"
        if result["speed_ms"] is not None:
            values += f"speed_ms = {result['speed_ms']}\n"
        values += f"measured_on = {json.dumps(measured_on)}\n"
        blocks[number] = block.replace("\n[model.licence]", f"{values}\n[model.licence]", 1)
    path.write_text("[[model]]\n".join(blocks))


def report(results, measured_on, args):
    folder = UNIT / "evaluations" / "reports" / f"{datetime.date.today()}-catalog"
    folder.mkdir(parents=True, exist_ok=True)
    facts = {"date": str(datetime.date.today()), "computer": measured_on, "t_score": T_SCORE,
             "onnxruntime": onnxruntime.__version__, "pillow": Image.__version__,
             "engine_build": "release" if "release" in Path(args.engine).resolve().parts else "debug",
             "results": results}
    (folder / "results.json").write_text(json.dumps(facts, indent=2) + "\n")
    lines = [
        "# Catalog check",
        "",
        f"Command: `catalog/check.py measure`. Computer: {measured_on}. Engine build: {facts['engine_build']}.",
        f"Reference: ONNX Runtime {facts['onnxruntime']}, Pillow {facts['pillow']}. `T_SCORE` {T_SCORE}.",
        "Per-photo differences and licences: [results.json](results.json).",
        "",
        "| Model | Outcome | Photos | Worst score difference | Memory (bytes) | Speed (ms) |",
        "| --- | --- | --- | --- | --- | --- |",
    ]
    for result in results:
        rows = result.get("photos", [])
        worst = max((row["worst_score_difference"] for row in rows), default="not measured")
        timed = result.get("speed_ms") or f"open: {result.get('speed_not_recorded', 'not measured')}"
        lines.append(f"| {result['id']} | {'passed' if result['passed'] else 'NOT passed'} | {len(rows)} "
                     f"| {worst} | {result.get('memory_bytes', 'not measured')} | {timed} |")
    for result in results:
        lines += ["", f"## {result['id']}", ""]
        lines += [f"Failed: {failure}." for failure in result["failures"]] or ["Every check held."]
    (folder / "README.md").write_text("\n".join(lines) + "\n")
    return folder


def measure(args):
    listed = photos()
    measured_on = computer()
    results = []
    for entry in entries():
        try:
            result = check(entry, args, listed)
        except (ValueError, OSError, KeyError) as error:
            result = {"id": entry["id"], "passed": False, "failures": [str(error)]}
        results.append(result)
        say(f"{result['id']}: {'passed' if result['passed'] else 'NOT passed'}, "
            f"memory {result.get('memory_bytes')}, speed {result.get('speed_ms')}; "
            f"{'; '.join(result['failures'])}")
        if args.record and "memory_bytes" in result:
            record(result, measured_on)
    say(f"report: {report(results, measured_on, args)}")
    return 0 if all(result["passed"] for result in results) else 1


def release(_args):
    """Every entry has its facts and a passed check on file (FR-8)."""
    reports = sorted((UNIT / "evaluations" / "reports").glob("*-catalog/results.json"))
    checked = json.loads(reports[-1].read_text())["results"] if reports else []
    passed = {r["id"] for r in checked if r["passed"] and len(r["photos"]) >= PHOTOS_NEEDED}
    open_ = []
    for entry in entries():
        wanted = ["memory_bytes", "speed_ms", "measured_on"]
        missing = [name for name in wanted if name not in entry]
        if not entry["licence"].get("url", "").startswith("https://"):
            missing.append("licence link")
        if not all(len(file.get("sha256", "")) == 64 for file in entry["files"]):
            missing.append("sha256")
        if entry["id"] not in passed:
            missing.append("passed check")
        if missing:
            open_.append(f"{entry['id']}: {', '.join(missing)}")
    for line in open_:
        say(f"not releasable: {line}")
    return 1 if open_ else 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    measuring = commands.add_parser("measure")
    measuring.add_argument("--serve", type=Path, default=UNIT / "target/release/torviello-serve")
    measuring.add_argument("--engine", type=Path,
                           default=ROOT / "torviello-engine/target/release/torviello-engine")
    measuring.add_argument("--models", type=Path, default=Path.home() / ".cache/torviello/serve-catalog")
    measuring.add_argument("--wait-minutes", type=float, default=15)
    measuring.add_argument("--record", action="store_true", help="write the values into catalog.toml")
    commands.add_parser("release")
    args = parser.parse_args()
    return measure(args) if args.command == "measure" else release(args)


if __name__ == "__main__":
    sys.exit(main())
