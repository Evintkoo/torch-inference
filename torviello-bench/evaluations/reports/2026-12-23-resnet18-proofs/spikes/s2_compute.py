# Copyright (c) 2026 Torviello.
"""S2: the same ResNet-18 weights on other compute paths. `prepare`, `accuracy`, `bench`.

`run` (internal) measures one arm in its own process so a crash in one path stops nothing else.
Built artifacts (INT8 models, CoreML cache) go to SPIKE_WORK, outside the repository.
"""

import io
import json
import os
import random
import resource
import subprocess
import sys
import threading
import time
from pathlib import Path
from statistics import median

import numpy as np  # noqa: E402
from benchlib.protocol import quality_cases  # noqa: E402
from common import MAIN_BENCH, append, gate, log
from PIL import Image  # noqa: E402
from pipelines import corpus  # noqa: E402


def emit(*parts):
    sys.stdout.write(" ".join(map(str, parts)) + "\n")
    sys.stdout.flush()


WORK = Path(os.environ["SPIKE_WORK"])
FIXTURES = MAIN_BENCH / "fixtures" / "models" / "resnet18"
ONNX, TS = FIXTURES / "resnet18.onnx", FIXTURES / "resnet18.pt"
INT8_ORT, INT8_TS = WORK / "resnet18.int8.onnx", WORK / "resnet18.int8.pt"
CPU_ARMS = ("fp32-torch", "fp32-ort", "int8-ort", "int8-torch")
ACCEL_ARMS = ("coreml-ane", "coreml-all", "coreml-nn-ane", "mps")
# arm -> (compute units, model format). MLProgram keeps the float32 graph; the older
# NeuralNetwork format lets the Neural Engine run it in float16.
UNITS = {
    "coreml-ane": ("CPUAndNeuralEngine", "MLProgram"),
    "coreml-all": ("ALL", "MLProgram"),
    "coreml-nn-ane": ("CPUAndNeuralEngine", "NeuralNetwork"),
}


def tensor(png):
    pixels = np.asarray(Image.open(io.BytesIO(png)).convert("RGB"), dtype=np.uint8)
    return (pixels.transpose(2, 0, 1)[None].astype(np.float32) / np.float32(255)).copy()


def eval_images():
    """The parity collector's five colours (model-sized) and the parity gate's corpus images."""
    quality = [
        np.broadcast_to(
            np.array(c["color"], np.float32)[None, :, None, None] / 255, (1, 3, 224, 224)
        ).copy()
        for c in quality_cases()
    ]
    return {"quality5": quality, "corpus": [tensor(corpus.png_image(i, 224)) for i in range(corpus.COUNT)]}


def calibration():
    return [tensor(corpus.png_image(i, 224, salt=99)) for i in range(32)]


def prepare():
    import onnx
    from onnxruntime.quantization import (
        CalibrationDataReader,
        QuantFormat,
        QuantType,
        quantize_static,
    )
    from onnxruntime.quantization.shape_inference import quant_pre_process

    WORK.mkdir(parents=True, exist_ok=True)
    name = onnx.load(str(ONNX)).graph.input[0].name

    class Reader(CalibrationDataReader):
        def __init__(self):
            self.rows = iter([{name: x} for x in calibration()])

        def get_next(self):
            return next(self.rows, None)

    pre = WORK / "resnet18.pre.onnx"
    quant_pre_process(str(ONNX), str(pre), skip_symbolic_shape=True)
    quantize_static(
        str(pre), str(INT8_ORT), Reader(), quant_format=QuantFormat.QDQ, per_channel=True,
        activation_type=QuantType.QInt8, weight_type=QuantType.QInt8,
    )
    log("int8-ort written", INT8_ORT.stat().st_size)
    try:
        import torch
        import torchvision
        from torch.ao.quantization import get_default_qconfig_mapping
        from torch.ao.quantization.quantize_fx import convert_fx, prepare_fx

        torch.backends.quantized.engine = "qnnpack"
        # The asset has no state dict, so rebuild it from the export seed and check it matches.
        torch.manual_seed(0)
        model = torchvision.models.resnet18(weights=None, num_classes=1000).eval()
        probe = torch.from_numpy(calibration()[0])
        with torch.inference_mode():
            assert (model(probe) - torch.jit.load(str(TS))(probe)).abs().max() < 1e-4
        example = torch.from_numpy(calibration()[0])
        prepared = prepare_fx(model, get_default_qconfig_mapping("qnnpack"), (example,))
        with torch.inference_mode():
            for x in calibration():
                prepared(torch.from_numpy(x))
        torch.jit.save(torch.jit.trace(convert_fx(prepared), example), str(INT8_TS))
        log("int8-torch written", INT8_TS.stat().st_size)
    except Exception as error:  # noqa: BLE001
        log("int8-torch skipped:", repr(error))


def build(arm, threads, profile=False):
    """Return (call(x) -> logits, per-thread setup, session or None)."""
    if arm in ("fp32-torch", "int8-torch", "mps"):
        import torch

        if arm == "int8-torch":
            torch.backends.quantized.engine = "qnnpack"
        device = "mps" if arm == "mps" else "cpu"
        # The asset holds its weights as graph constants, so `.to("mps")` would leave them on
        # the CPU; map_location rewrites them.
        module = torch.jit.load(
            str(INT8_TS if arm == "int8-torch" else TS), map_location=device
        ).eval()
        torch.set_num_threads(threads)

        def call(x):
            with torch.inference_mode():
                return module(torch.from_numpy(x).to(device)).cpu().numpy()

        return call, lambda: torch.set_num_threads(threads), None
    import onnxruntime as ort

    options = ort.SessionOptions()
    options.intra_op_num_threads, options.inter_op_num_threads = threads, 1
    options.log_severity_level = 3
    options.enable_profiling = profile
    options.profile_file_prefix = str(WORK / f"profile-{arm}")
    providers = ["CPUExecutionProvider"]
    if arm in UNITS:
        options.add_free_dimension_override_by_name("batch", 1)
        cache = WORK / f"cache-{arm}"
        cache.mkdir(parents=True, exist_ok=True)
        providers = [
            ("CoreMLExecutionProvider", {
                "MLComputeUnits": UNITS[arm][0], "ModelFormat": UNITS[arm][1],
                "ModelCacheDirectory": str(cache),
            }),
            "CPUExecutionProvider",
        ]
    path = INT8_ORT if arm == "int8-ort" else ONNX
    session = ort.InferenceSession(str(path), options, providers=providers)
    name = session.get_inputs()[0].name
    return (lambda x: session.run(None, {name: x})[0]), lambda: None, session


def log_softmax(row):
    row = row.astype(np.float64) - row.max()
    return np.maximum(row - np.log(np.exp(row).sum()), np.log(1e-12))


def outputs(arm, out):
    call, _, session = build(arm, 2, profile=arm in UNITS)
    rows = {k: np.concatenate([call(x) for x in xs]) for k, xs in eval_images().items()}
    np.savez(out, **rows)
    if session is not None and arm in UNITS:
        nodes = {}
        for event in json.loads(Path(session.end_profiling()).read_text()):
            provider = event.get("args", {}).get("provider")
            if provider:
                nodes.setdefault(provider, set()).add(event["name"])
        log(arm, "nodes by provider:", {k: len(v) for k, v in nodes.items()})


def accuracy():
    reference = None
    if (WORK / "out-fp32-torch.npz").exists():
        reference = dict(np.load(WORK / "out-fp32-torch.npz"))
    only = os.environ.get("SPIKE_ARMS", "").split()
    for arm in CPU_ARMS + ACCEL_ARMS:
        if only and arm not in only:
            continue
        if arm == "int8-torch" and not INT8_TS.exists():
            continue
        power = gate()["power"]
        out = WORK / f"out-{arm}.npz"
        done = subprocess.run([sys.executable, __file__, "outputs", arm, str(out)])
        if done.returncode:
            append("s2-accuracy.jsonl", {"arm": arm, "failed": done.returncode})
            continue
        rows = dict(np.load(out))
        reference = reference or rows
        for split, got in rows.items():
            want = reference[split]
            row = {
                "arm": arm, "split": split, "n": len(want), "power": power,
                "top1_agree": int((got.argmax(1) == want.argmax(1)).sum()),
                "top5_overlap": round(float(np.mean([
                    len(set(np.argsort(g)[-5:]) & set(np.argsort(w)[-5:])) / 5
                    for g, w in zip(got, want, strict=False)
                ])), 3),
                "max_abs_logit_diff": float(np.abs(got - want).max()),
                "max_abs_logscore_diff": float(max(
                    np.abs(log_softmax(g) - log_softmax(w)).max() for g, w in zip(got, want, strict=False)
                )),
                "ref_logit_std": round(float(want.std()), 4),
                "ref_top1_margin_median": float(np.median(
                    np.sort(want, 1)[:, -1] - np.sort(want, 1)[:, -2]
                )),
            }
            append("s2-accuracy.jsonl", row)
            log(row)


def run(arm, clients, threads, seconds=6.0):
    call, setup, _ = build(arm, threads)
    x = tensor(corpus.png_image(0, 224))
    for _ in range(15):
        call(x)
    samples, stop = [[] for _ in range(clients)], threading.Event()
    barrier = threading.Barrier(clients + 1)

    def loop(mine):
        setup()
        call(x)
        barrier.wait()
        while not stop.is_set():
            start = time.perf_counter()
            call(x)
            mine.append((time.perf_counter() - start) * 1000)

    workers = [threading.Thread(target=loop, args=(s,)) for s in samples]
    for w in workers:
        w.start()
    barrier.wait()
    before, started = resource.getrusage(resource.RUSAGE_SELF), time.perf_counter()
    time.sleep(seconds)
    stop.set()
    for w in workers:
        w.join()
    wall = time.perf_counter() - started
    after = resource.getrusage(resource.RUSAGE_SELF)
    cpu = after.ru_utime + after.ru_stime - before.ru_utime - before.ru_stime
    count = sum(map(len, samples))
    emit(json.dumps({
        "img_s": round(count / wall, 1),
        "ms_median": round(median([v for s in samples for v in s]), 2),
        "process_cores": round(cpu / wall, 2),
        "cpu_ms_per_image": round(cpu / count * 1000, 2),
    }))


def bench(rounds):
    rng = random.Random(89)  # noqa: S311
    cells = [(a, c, t) for a in CPU_ARMS for c, t in ((1, 2), (1, 1), (2, 1))]
    cells += [(a, c, 1) for a in ACCEL_ARMS for c in (1, 2)]
    only = os.environ.get("SPIKE_ARMS", "").split()
    cells = [c for c in cells if not only or c[0] in only]
    for index in range(rounds):
        rng.shuffle(cells)
        for arm, clients, threads in cells:
            host = gate()
            done = subprocess.run(
                [sys.executable, __file__, "run", arm, str(clients), str(threads)],
                capture_output=True, text=True, timeout=300,
            )
            row = {"round": index, "arm": arm, "clients": clients, "threads": threads,
                   "load1": host["load1"], "busy": host["cpu_busy_pct"],
                   "load1_after": os.getloadavg()[0]}
            if done.returncode:
                row["failed"] = done.stderr[-400:]
            else:
                row |= json.loads(done.stdout.strip().splitlines()[-1])
            append("s2-bench.jsonl", row)
            log(row)


if __name__ == "__main__":
    command, *rest = sys.argv[1:]
    if command == "prepare":
        gate()
        prepare()
    elif command == "accuracy":
        accuracy()
    elif command == "outputs":
        outputs(rest[0], rest[1])
    elif command == "run":
        run(rest[0], int(rest[1]), int(rest[2]))
    else:
        bench(int(rest[0]) if rest else 3)
