# Copyright (c) 2026 Torviello.
"""H1, H2, H3, H5: one engine binary with `inference_scaled_jpeg` off and on, CoreML model.

usage: after_scaled.py parity|time ENGINE_BINARY PHOTO_DIR OUT.json  (run from torviello-bench/benchmarks)
"""

import http.client
import io
import json
import math
import os
import sys
import tempfile
from pathlib import Path
from statistics import median

from benchlib import accel
from benchlib.contenders.base import Config
from benchlib.contenders.engine import Engine
from benchlib.loadgen import LoadSpec, run_load
from benchlib.workloads import BY_ID, request_for
from PIL import Image
from pipelines import corpus

W = BY_ID["w2-classify-resnet18"]
ROUTE = request_for(W, 0).route


def jpeg(index, size):
    out = io.BytesIO()
    Image.open(io.BytesIO(corpus.png_image(index, size))).save(out, "JPEG", quality=90)
    return out.getvalue()


def form(image):
    mark = b"scaled-jpeg"
    head = b"--" + mark + b'\r\nContent-Disposition: form-data; name="model_id"\r\n\r\n'
    head += W.model_id.encode() + b"\r\n--" + mark
    head += b'\r\nContent-Disposition: form-data; name="images"; filename="a.jpg"\r\n'
    body = head + b"Content-Type: image/jpeg\r\n\r\n" + image + b"\r\n--" + mark + b"--\r\n"
    return body, "multipart/form-data; boundary=" + mark.decode()


class Running:
    def __init__(self, binary, on, debug=False):
        env = {"TORCH_SCALED_JPEG": "true" if on else "false", "TORCH_PREPARE_SLOTS": "2"}
        if debug:
            env["RUST_LOG"] = "info,torviello_engine=debug"
        self.engine = Engine(binary=binary, variant="coreml", extra_env=env)

    def __enter__(self):
        self.directory = tempfile.TemporaryDirectory()
        self.handle = self.engine.start(Path(self.directory.name), Config(2, 1), [W.model_id])
        return self

    def __exit__(self, *_):
        self.engine.stop(self.handle)
        self.directory.cleanup()

    def scores(self, image):
        body, kind = form(image)
        connection = http.client.HTTPConnection("127.0.0.1", self.handle.port, timeout=60)
        connection.request("POST", ROUTE, body, {"Content-Type": kind})
        response = connection.getresponse()
        data = response.read()
        connection.close()
        if response.status != 200:
            raise RuntimeError((response.status, data[:200]))
        return json.loads(data)["data"][0]["predictions"]

    def load(self, image, clients, seconds):
        body, kind = form(image)
        return run_load(LoadSpec(self.handle.base_url + ROUTE, body, kind, clients, 0, seconds))

    def prepares(self):
        found = []
        for line in (Path(self.directory.name) / "engine.log").read_text().splitlines():
            fields = json.loads(line).get("fields", {}) if line.startswith("{") else {}
            if fields.get("event") == "prepare_done":
                found.append((fields["decode_us"] + fields["resize_us"], fields["scaled"]))
        return found


def parity(binary, photos):
    images = [jpeg(i, 1024) for i in range(corpus.COUNT)] + list(photos.values())
    answers = {}
    for on in (False, True):
        with Running(binary, on) as engine:
            answers[on] = [engine.scores(image) for image in images]
    worst, same = 0.0, 0
    for a, b in zip(answers[True], answers[False], strict=True):
        same += a[0]["label"] == b[0]["label"]
        old = {p["label"]: p["score"] for p in b}
        shared = [p for p in a if p["label"] in old]
        worst = max([worst] + [abs(math.log(p["score"] / old[p["label"]])) for p in shared])
    return {"images": len(images), "same_top": same, "worst_log_score_change": round(worst, 5)}


def timing(binary, photos, rounds=3):
    images = {"noise-224": jpeg(0, 224), "noise-1024": jpeg(0, 1024), **photos}
    rows = []
    for index in range(rounds):
        for on in (False, True) if index % 2 else (True, False):
            for name, image in images.items():
                host = accel.quiet(3600)
                with Running(binary, on, debug=True) as engine:
                    engine.load(image, 1, 1.5)
                    seen = engine.prepares()
                    row = {"round": index, "on": on, "image": name}
                    row["prepare_ms"] = round(median(v for v, _ in seen) / 1000, 3)
                    row["scaled"] = seen[-1][1]
                    for clients in (1, 2):
                        row[f"rps_{clients}"] = round(engine.load(image, clients, 1.5).rps, 1)
                rows.append(row | {"load1": host["load1"], "busy": host["cpu_busy_pct"]})
    out = {}
    for name in images:
        cell = {}
        for key, better in (("prepare_ms", min), ("rps_1", max), ("rps_2", max)):
            off = [r[key] for r in rows if r["image"] == name and not r["on"]]
            on = [r[key] for r in rows if r["image"] == name and r["on"]]
            ratio = median(off) / median(on) if better is min else median(on) / median(off)
            apart = max(on) < min(off) if better is min else min(on) > max(off)
            cell[key] = [median(off), median(on), round(ratio, 2), apart]
        out[name] = cell
    return {"summary [off, on, times better, separated]": out, "rows": rows}


def main():
    mode, binary, folder, out = sys.argv[1:5]
    photos = {p.stem: p.read_bytes() for p in sorted(Path(folder).glob("*.jpg"))}
    work = parity if mode == "parity" else timing
    result = {"label": accel.LABEL, **work(Path(binary).expanduser(), photos)}
    Path(out).parent.mkdir(parents=True, exist_ok=True)
    Path(out).write_text(json.dumps(result, indent=1) + "\n", encoding="utf-8")
    shown = {k: v for k, v in result.items() if k != "rows"}
    sys.stdout.write(json.dumps(shown, indent=1) + os.linesep)


main()
