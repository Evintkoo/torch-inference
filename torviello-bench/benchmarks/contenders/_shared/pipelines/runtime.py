# Copyright (c) 2026 Torviello.
"""Forward-pass runtimes behind one protocol: TorchScript via torch, or ONNX Runtime (CPU)."""

from __future__ import annotations

from typing import Protocol

import numpy as np

from . import registry


class Runtime(Protocol):
    kind: str

    def forward(self, model_id: str, x: np.ndarray) -> np.ndarray:
        """float32 in, float32 out, no post-processing (softmax and ranking live in the routes)."""

    def labels(self, model_id: str) -> list[str]: ...

    def spec(self, model_id: str) -> registry.ModelSpec: ...


class _Specs:
    def labels(self, model_id: str) -> list[str]:
        return list(registry.spec(model_id).labels)

    def spec(self, model_id: str) -> registry.ModelSpec:
        return registry.spec(model_id)


def _linear_classifier_module():
    """torch module equal to the engine's reference linear classifier (logits, then softmax)."""
    import torch

    model = registry.tensor_model_json()
    linear = torch.nn.Linear(int(model["input_dim"]), len(model["classes"]))
    with torch.no_grad():
        linear.weight.copy_(torch.tensor(model["weights"], dtype=torch.float32))
        linear.bias.copy_(torch.tensor(model["bias"], dtype=torch.float32))
    return torch.nn.Sequential(linear, torch.nn.Softmax(dim=1)).eval()


class TorchRuntime(_Specs):
    """`torch.jit.load` of the same asset the engine loads, run under inference_mode."""

    kind = "torch"

    def __init__(self, threads: int = 1) -> None:
        import torch

        torch.set_num_threads(threads)
        self._torch = torch
        self._modules: dict[str, object] = {}

    def _module(self, model_id: str):
        module = self._modules.get(model_id)
        if module is None:
            if model_id == registry.TENSOR_MODEL:
                module = _linear_classifier_module()
            else:
                module = self._torch.jit.load(
                    str(registry.torchscript_path(model_id)), map_location="cpu"
                )
                module.eval()
            self._modules[model_id] = module
        return module

    def forward(self, model_id: str, x: np.ndarray) -> np.ndarray:
        module = self._module(model_id)
        with self._torch.inference_mode():
            output = module(self._torch.from_numpy(np.ascontiguousarray(x, dtype=np.float32)))
        return output.to(self._torch.float32).numpy()


class OrtRuntime(_Specs):
    """ONNX Runtime with a fixed intra-op thread count: on the CPU, or on CoreML with the
    options the engine uses (ticket 0087) when `coreml` is set."""

    kind = "ort"

    def __init__(self, threads: int = 1, coreml: bool = False) -> None:
        import onnxruntime

        self._ort = onnxruntime
        self._threads = threads
        self._coreml = coreml
        self._sessions: dict[str, object] = {}

    def _session(self, model_id: str):
        session = self._sessions.get(model_id)
        if session is None:
            options = self._ort.SessionOptions()
            options.intra_op_num_threads = self._threads
            options.inter_op_num_threads = 1
            options.log_severity_level = 3
            providers: list[object] = ["CPUExecutionProvider"]
            if self._coreml:
                options.add_free_dimension_override_by_name("batch", 1)
                units = {
                    "MLComputeUnits": "CPUAndNeuralEngine",
                    "ModelFormat": "NeuralNetwork",
                }
                providers.insert(0, ("CoreMLExecutionProvider", units))
            session = self._ort.InferenceSession(
                str(registry.onnx_path(model_id)), options, providers=providers
            )
            self._sessions[model_id] = session
        return session

    def forward(self, model_id: str, x: np.ndarray) -> np.ndarray:
        session = self._session(model_id)
        name = session.get_inputs()[0].name
        (output,) = session.run(None, {name: np.ascontiguousarray(x, dtype=np.float32)})
        return np.asarray(output, dtype=np.float32)
