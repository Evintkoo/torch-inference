#!/usr/bin/env -S uv run --script
# Copyright (c) 2026 Torviello.
# /// script
# requires-python = ">=3.11,<3.15"
# dependencies = ["numpy", "onnxruntime==1.32.0", "pillow==13.0.0"]
# ///
"""Checks every catalog model through the real Serve and engine (FR-8).

`check.py measure` compares the engine's answers with ONNX Runtime given the
preparation in the maker's own config, and measures memory and speed. A
classifier is asked a second time with the Neural Engine on, which has to be the
one that answers. It needs a debug build of Serve, which alone takes the catalog
from a file.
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

import rules
from rules import CONFIDENCE, PHOTOS_NEEDED, T_SCORE, T_SCORE_NE

CATALOG = Path(__file__).resolve().parent
UNIT = CATALOG.parent
ROOT = UNIT.parent
CALM_LOAD = 5.0  # load1 above this makes a time unfit to record
TIMED_REQUESTS = 30
LABELS = {"imagenet-1k": "imagenet-1k.txt", "coco-80": "coco-80.txt"}
FILTERS = {"bicubic": Image.Resampling.BICUBIC, "triangle": Image.Resampling.BILINEAR}


def say(text):
    sys.stdout.write(text + "\n")
    sys.stdout.flush()


def entries():
    return tomllib.loads((CATALOG / "catalog.toml").read_text())["model"]


def photos(folder):
    return rules.photo_files((CATALOG / "photos.txt").read_text(), ROOT, folder)


def labels_bytes(name):
    return (CATALOG / "labels" / LABELS[name]).read_bytes()


def maker_config(entry, folder):
    """The maker's preprocessor_config.json of the pinned revision."""
    path = folder / entry["id"] / "preprocessor_config.json"
    if not path.is_file():
        url = (f"https://huggingface.co/{entry['repository']}/resolve/{entry['revision']}/"
               "preprocessor_config.json")
        path.parent.mkdir(parents=True, exist_ok=True)
        say(f"fetching {url}")
        with urllib.request.urlopen(url, timeout=60) as answer:
            path.write_bytes(answer.read())
    return rules.maker(json.loads(path.read_text()))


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


def prepared(wanted, photo):
    """The maker's preparation of one photo, as the model reads it."""
    side, shorter = wanted["size"], wanted["resize_shorter"]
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
    if wanted["image_mean"]:
        values = (values - wanted["image_mean"]) / wanted["image_std"]
    return values.transpose(2, 0, 1)[None].astype(np.float32)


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


def compare(task, wanted, session, labels, photo, answer, judge=rules.judge_scores):
    """(worst score difference, what is wrong or None, unmatched objects) for one photo."""
    inputs = {session.get_inputs()[0].name: prepared(wanted, photo)}
    names = [output.name for output in session.get_outputs()]
    outputs = dict(zip(names, session.run(None, inputs)))
    if task == "classification":
        logits = outputs[names[0]][0].astype(np.float64)
        shares = np.exp(logits - logits.max())
        shares /= shares.sum()
        reference = {label: float(share) for label, share in zip(labels, shares)}
        return (*judge(answer["data"][0]["predictions"], reference), [])
    with Image.open(photo) as picture:
        size = picture.size
    expected = reference_boxes(outputs["logits"][0], outputs["pred_boxes"][0], size, labels)
    worst, unmatched, off = rules.judge_boxes(expected, answer["data"]["detections"])
    wrong = off + unmatched
    return worst, f"objects that differ: {', '.join(wrong)}" if wrong else None, unmatched


class Serve:
    """A Serve of its own with one catalog model already downloaded."""

    def __init__(self, args, entry, file, neural_engine=False):
        self.data = Path(tempfile.mkdtemp(prefix="catalog-check-"))
        if neural_engine:
            (self.data / "settings.json").write_text(json.dumps({"neural_engine": True}))
        folder = self.data / "models" / entry["id"]
        folder.mkdir(parents=True)
        shutil.copyfile(file, folder / "asset.bin")
        manifest = {"model_id": entry["id"], "digest": f"sha256:{entry['files'][0]['sha256']}",
                    "size_bytes": file.stat().st_size, "activated_at": 0}
        (folder / "manifest.json").write_text(json.dumps(manifest))
        block = rules.blocks((CATALOG / "catalog.toml").read_text())[entry["id"]]
        block = "".join(line for line in block.splitlines(True) if not line.startswith("passed "))
        catalog = self.data / "catalog.toml"
        catalog.write_text("[[model]]\npassed = true\n" + block)
        with socket.socket() as free:
            free.bind(("127.0.0.1", 0))
            port = free.getsockname()[1]
        command = [args.serve, "--no-open", "--data-dir", self.data, "--port", str(port),
                   "--engine", args.engine, "--catalog", catalog]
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

    def load(self, entry):
        """Loads the model, after unloading it if need be; the time it took in ms."""
        begun = time.perf_counter()
        self.call(f"/engine/models/{entry['id']}/load", b"")
        return round((time.perf_counter() - begun) * 1000)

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


def ask_all(serve, entry, listed, reference, judge=rules.judge_scores, first=None):
    """One row for every photo, and the backends that answered."""
    rows, backends = [], set()
    for number, (photo, licence) in enumerate(listed):
        answer = first if number == 0 and first else serve.ask(entry, photo)
        backends.add(answer["meta"]["backend"])
        worst, wrong, unmatched = compare(entry["task"], *reference, photo, answer, judge)
        name = str(photo.relative_to(ROOT)) if photo.is_relative_to(ROOT) else photo.name
        rows.append({"photo": name, "licence": licence, "worst_score_difference": round(float(worst), 5),
                     "wrong": wrong, "unmatched": unmatched})
    return rows, "+".join(sorted(backends))


def wrong_rows(rows):
    return [f"{row['photo']}: {row['wrong']}" for row in rows if row["wrong"]]


def neural_run(args, entry, file, listed, reference):
    """The same photos with the Neural Engine on, and what the first load costs."""
    serve = Serve(args, entry, file, neural_engine=True)
    try:
        first_load_ms = serve.load(entry)
        rows, backend = ask_all(serve, entry, listed, reference, rules.judge_neural)
        serve.call(f"/engine/models/{entry['id']}/unload", b"")
        second_load_ms = serve.load(entry)
    finally:
        serve.close()
    failures = wrong_rows(rows)
    if backend != "coreml":
        failures.append(f"answered by {backend}, not by CoreML")
    return {"passed": not failures, "failures": failures, "backend": backend, "photos": rows,
            "first_load_ms": first_load_ms, "second_load_ms": second_load_ms}


def check(entry, args, listed):
    labels = labels_bytes(entry["labels"]).decode().splitlines()
    block = rules.blocks((CATALOG / "catalog.toml").read_text())[entry["id"]]
    digest = rules.entry_digest(block, labels_bytes(entry["labels"]))
    file = model_file(entry, args.models)
    wanted = maker_config(entry, args.configs)
    session = onnxruntime.InferenceSession(str(file), providers=["CPUExecutionProvider"])
    reference = (wanted, session, labels)
    serve = Serve(args, entry, file)
    try:
        version = json.loads(serve.call("/api/status"))["engine"]["version"]
        before = serve.engine_memory()
        load_ms = serve.load(entry)
        first = serve.ask(entry, listed[0][0])
        memory = serve.engine_memory() - before
        rows, _ = ask_all(serve, entry, listed, reference, first=first)
        speed_ms, unrecorded = speed(serve, entry, listed[0][0], args)
    finally:
        serve.close()
    failures = wrong_rows(rows)
    if differs := rules.differences(entry["input"], wanted):
        failures.append(f"preparation: {differs}")
    if len(listed) < PHOTOS_NEEDED:
        failures.append(f"only {len(listed)} photos, {PHOTOS_NEEDED} are needed")
    result = {"id": entry["id"], "entry_sha256": digest, "failures": failures, "photos": rows,
              "memory_bytes": memory, "speed_ms": speed_ms, "speed_not_recorded": unrecorded,
              "engine_version": version, "load_ms": load_ms}
    if entry["task"] == "classification":
        result["neural_engine"] = neural_run(args, entry, file, listed, reference)
        failures += [f"Neural Engine: {failure}" for failure in result["neural_engine"]["failures"]]
    result["passed"] = not failures
    return result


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


def report(results, measured_on, args):
    folder = UNIT / "evaluations" / "reports" / f"{datetime.date.today()}-catalog"
    folder.mkdir(parents=True, exist_ok=True)
    facts = {"date": str(datetime.date.today()), "computer": measured_on, "t_score": T_SCORE,
             "t_score_ne": T_SCORE_NE,
             "photos_sha256": rules.photos_digest((CATALOG / "photos.txt").read_text()),
             "onnxruntime": onnxruntime.__version__, "pillow": Image.__version__,
             "engine_version": next((r["engine_version"] for r in results if "engine_version" in r), None),
             "engine_build": "release" if "release" in Path(args.engine).resolve().parts else "debug",
             "results": results}
    (folder / "results.json").write_text(json.dumps(facts, indent=2) + "\n")
    lines = [
        "# Catalog check, as run",
        "",
        "Written by `check.py`; what people add belongs in README.md, which a run leaves alone.",
        "",
        f"Command: `catalog/check.py measure`. Computer: {measured_on}. Engine build: {facts['engine_build']}.",
        f"Reference: ONNX Runtime {facts['onnxruntime']}, Pillow {facts['pillow']}. `T_SCORE` {T_SCORE}.",
        f"Engine: {facts['engine_version']}.",
        f"With the Neural Engine on: `T_SCORE_NE` {T_SCORE_NE}; another top class passes only when the reference",
        "has it less than that behind its first.",
        "Per-photo differences and licences: [results.json](results.json).",
        "",
        "| Model | Outcome | Photos | Worst score difference | Memory (bytes) | Speed (ms) |",
        "| --- | --- | --- | --- | --- | --- |",
    ]
    for result in results:
        rows = result.get("photos", [])
        worst = max((row["worst_score_difference"] for row in rows), default="not measured")
        timed = result.get("speed_ms") or f"open: {result.get('speed_not_recorded', 'not measured')}"
        if since := result.get("speed_from"):
            timed = (f"{timed}, kept from {since['date']} (engine {since['engine_version']}): "
                     f"{result['speed_not_recorded']}")
        lines.append(f"| {result['id']} | {'passed' if result['passed'] else 'NOT passed'} | {len(rows)} "
                     f"| {worst} | {result.get('memory_bytes', 'not measured')} | {timed} |")
    neural = [result for result in results if "neural_engine" in result]
    if neural:
        lines += ["", "With the Neural Engine on:", "",
                  "| Model | Outcome | Answered by | Worst score difference | First load (ms) | Next load (ms) |",
                  "| --- | --- | --- | --- | --- | --- |"]
    for result in neural:
        run = result["neural_engine"]
        worst = max(row["worst_score_difference"] for row in run["photos"])
        lines.append(f"| {result['id']} | {'passed' if run['passed'] else 'NOT passed'} | {run['backend']} "
                     f"| {worst} | {run['first_load_ms']} (processor {result['load_ms']}) "
                     f"| {run['second_load_ms']} |")
    for result in results:
        lines += ["", f"## {result['id']}", ""]
        lines += [f"Failed: {failure}." for failure in result["failures"]] or ["Every check held."]
    (folder / "check.md").write_text("\n".join(lines) + "\n")
    return folder


def last_report():
    reports = sorted((UNIT / "evaluations" / "reports").glob("*-catalog/results.json"))
    return json.loads(reports[-1].read_text()) if reports else None


def measure(args):
    listed = photos(args.photos_dir)
    measured_on = computer()
    before = last_report()
    results = []
    for entry in entries():
        try:
            result = check(entry, args, listed)
            if result["speed_ms"] is None:
                # A busy computer: an earlier time of the same entry stays, said to be earlier.
                speed_ms, since = rules.earlier_speed(before, measured_on, entry["id"], result["entry_sha256"])
                if since:
                    result.update(speed_ms=speed_ms, speed_from=since)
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
    """Every entry has its facts and a passed check of itself on file (FR-8)."""
    facts = last_report()
    labels = {name: labels_bytes(name) for name in LABELS}
    gaps = rules.release_gaps((CATALOG / "catalog.toml").read_text(), facts,
                              (CATALOG / "photos.txt").read_text(), labels)
    for line in gaps:
        say(f"not releasable: {line}")
    return 1 if gaps else 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    measuring = commands.add_parser("measure")
    measuring.add_argument("--serve", type=Path, default=UNIT / "target/debug/torviello-serve")
    measuring.add_argument("--engine", type=Path,
                           default=ROOT / "torviello-engine/target/release/torviello-engine")
    measuring.add_argument("--models", type=Path, default=Path.home() / ".cache/torviello/serve-catalog")
    measuring.add_argument("--configs", type=Path, default=Path.home() / ".cache/torviello/serve-mock/cfg")
    measuring.add_argument("--photos-dir", type=Path,
                           default=Path.home() / ".cache/torviello/serve-catalog/photos")
    measuring.add_argument("--wait-minutes", type=float, default=15)
    measuring.add_argument("--record", action="store_true", help="write the values into catalog.toml")
    commands.add_parser("release")
    args = parser.parse_args()
    return measure(args) if args.command == "measure" else release(args)


if __name__ == "__main__":
    sys.exit(main())
