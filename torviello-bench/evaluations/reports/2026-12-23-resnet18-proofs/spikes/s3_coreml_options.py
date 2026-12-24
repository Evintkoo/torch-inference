# Copyright (c) 2026 Torviello.
"""S3: which CoreML options make ResNet-18 fastest? One process, arms rotated over rounds."""
import sys
import time
from statistics import median

import numpy as np
import onnxruntime as ort
from pipelines import registry


def emit(*parts):
    sys.stdout.write(" ".join(map(str, parts)) + "\n")
    sys.stdout.flush()


PATH = str(registry.onnx_path(registry.BENCH_RESNET))
BASE = {"MLComputeUnits": "CPUAndNeuralEngine", "ModelFormat": "NeuralNetwork"}
ARMS = {
    "nn ane b1 (engine today)": (BASE, 1, 0.0),
    "nn ane b1, 1 ms idle between runs": (BASE, 1, 0.001),
    "nn all b1": (BASE | {"MLComputeUnits": "ALL"}, 1, 0.0),
    "nn ane b1 static": (BASE | {"RequireStaticInputShapes": "1"}, 1, 0.0),
    "nn ane b1 fast": (BASE | {"SpecializationStrategy": "FastPrediction"}, 1, 0.0),
    "mlprogram ane b1 fast": (BASE | {"ModelFormat": "MLProgram", "SpecializationStrategy": "FastPrediction"}, 1, 0.0),
    "nn ane b2": (BASE, 2, 0.0),
    "nn ane b4": (BASE, 4, 0.0),
    "nn ane b8": (BASE, 8, 0.0),
}
runs = {}
for name, (options, batch, _) in ARMS.items():
    so = ort.SessionOptions()
    so.add_free_dimension_override_by_name("batch", batch)
    so.log_severity_level = 3
    try:
        session = ort.InferenceSession(PATH, so, providers=[("CoreMLExecutionProvider", options), "CPUExecutionProvider"])
    except Exception as error:  # noqa: BLE001
        emit(name, "failed", str(error)[:120])
        continue
    x = {session.get_inputs()[0].name: np.random.default_rng(0).random((batch, 3, 224, 224), np.float32)}
    for _ in range(10):
        session.run(None, x)
    runs[name] = (session, x, batch, [])
for _ in range(6):
    for name, (session, x, batch, times) in runs.items():
        for _ in range(60):
            if ARMS[name][2]:
                time.sleep(ARMS[name][2])
            start = time.perf_counter()
            session.run(None, x)
            times.append((time.perf_counter() - start) * 1000 / batch)
for name, (_, _, _, times) in runs.items():
    emit(f"{name:36s} ms/image median {median(times):.2f}  p10 {sorted(times)[len(times) // 10]:.2f}")
