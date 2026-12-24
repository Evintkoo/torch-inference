# Copyright (c) 2026 Torviello.
"""S1: how a 1024x1024 JPEG request splits into decode and resize, and what scaled decode could save.

usage: s1_decode_split.py ENGINE_BINARY  (run from torviello-bench/benchmarks)
The engine figures are its own `prepare_done` events. The Pillow figures only show the size of the
prize: libjpeg-turbo decoding in full against decoding straight to a quarter of the size.
"""

import io
import json
import os
import sys
import tempfile
import time
from pathlib import Path
from statistics import median

from benchlib.contenders.base import Config
from benchlib.contenders.engine import Engine
from benchlib.loadgen import LoadSpec, run_load
from benchlib.workloads import BY_ID, request_for
from pipelines import corpus
from PIL import Image

W = BY_ID["w2-classify-resnet18"]


def jpeg(size):
    out = io.BytesIO()
    Image.open(io.BytesIO(corpus.png_image(0, size))).save(out, "JPEG", quality=90)
    return out.getvalue()


def multipart(image):
    mark = b"decode-spike"
    parts = b"--" + mark + b'\r\nContent-Disposition: form-data; name="model_id"\r\n\r\n'
    parts += W.model_id.encode() + b"\r\n--" + mark
    parts += b'\r\nContent-Disposition: form-data; name="images"; filename="a.jpg"\r\n'
    parts += b"Content-Type: image/jpeg\r\n\r\n" + image + b"\r\n--" + mark + b"--\r\n"
    return parts, "multipart/form-data; boundary=" + mark.decode()


def timed(work, repeats=60):
    times = []
    for _ in range(repeats):
        start = time.perf_counter()
        work()
        times.append((time.perf_counter() - start) * 1000)
    return round(median(times), 2)


def pillow(blob, scaled):
    image = Image.open(io.BytesIO(blob))
    if scaled:
        image.draft("RGB", (224, 224))
    image.load()
    return image


def main(binary):
    os.environ["RUST_LOG"] = "info,torviello_engine=debug"
    rows = []
    for size in (224, 512, 1024):
        blob = jpeg(size)
        engine = Engine(binary=binary, variant="coreml", extra_env={"TORCH_PREPARE_SLOTS": "2"})
        with tempfile.TemporaryDirectory() as directory:
            handle = engine.start(Path(directory), Config(2, 1), [W.model_id])
            try:
                body, kind = multipart(blob)
                url = handle.base_url + request_for(W, 0).route
                result = run_load(LoadSpec(url, body, kind, 1, 0, 4.0))
                found = {"decode_us": [], "resize_us": [], "run_us": []}
                for line in (Path(directory) / "engine.log").read_text().splitlines():
                    fields = json.loads(line).get("fields", {}) if line.startswith("{") else {}
                    for key, values in found.items():
                        if key in fields:
                            values.append(fields[key])
            finally:
                engine.stop(handle)
        rows.append(
            {
                "size": size, "jpeg_bytes": len(blob), "rps": round(result.rps, 1),
                "p50_ms": round(result.p50_ms, 2), "errors": result.errors,
                **{k: median(v) for k, v in found.items() if v},
                "pillow_full_ms": timed(lambda b=blob: pillow(b, False)),
                "pillow_scaled_ms": timed(lambda b=blob: pillow(b, True)),
                "pillow_scaled_to": pillow(blob, True).size, "load1": round(os.getloadavg()[0], 1),
            }
        )  # fmt: skip
        sys.stdout.write(json.dumps(rows[-1]) + "\n")
        sys.stdout.flush()


main(Path(sys.argv[1]).expanduser())
