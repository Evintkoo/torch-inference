# Copyright (c) 2026 Torviello.
"""A real engine process (TorchScript build) and both runtimes, shared by every test."""

from __future__ import annotations

import base64
import hashlib
import hmac
import http.client
import json
import os
import shutil
import socket
import subprocess
import time
from dataclasses import dataclass
from pathlib import Path

import pytest
from pipelines import registry
from pipelines.runtime import OrtRuntime, TorchRuntime

REPO_ROOT = registry.REPO_ROOT
SECRET = "bench-differential-secret-0123456789-abcdef"  # noqa: S105 (test-only JWT secret)
TOLERANCE = {"torch": 1e-5, "ort": 1e-4}


def _b64(raw: bytes) -> str:
    return base64.urlsafe_b64encode(raw).rstrip(b"=").decode()


def make_jwt(secret: str) -> str:
    header = _b64(json.dumps({"alg": "HS256", "typ": "JWT"}).encode())
    claims = _b64(
        json.dumps(
            {
                "sub": "pipeline-test",
                "roles": ["operator", "inference"],
                "actor": "pipeline-test",
                "exp": int(time.time()) + 3600,
            }
        ).encode()
    )
    signature = hmac.new(secret.encode(), f"{header}.{claims}".encode(), hashlib.sha256).digest()
    return f"{header}.{claims}.{_b64(signature)}"


def engine_binary() -> Path:
    override = os.environ.get("TORVIELLO_ENGINE_BIN")
    candidates = [Path(override)] if override else []
    candidates += [
        REPO_ROOT / "target/release/torviello-engine",
        REPO_ROOT / "target/debug/torviello-engine",
    ]
    for candidate in candidates:
        if candidate.is_file():
            return candidate
    raise RuntimeError(
        "no engine binary: build with `cargo build --release --locked -j 2 --features torchscript "
        "-p torviello-engine` or set TORVIELLO_ENGINE_BIN"
    )


@dataclass
class Engine:
    port: int
    token: str

    def request(
        self, method: str, path: str, body: bytes = b"", content_type: str = "application/json"
    ):
        connection = http.client.HTTPConnection("127.0.0.1", self.port, timeout=60)
        headers = {"Authorization": f"Bearer {self.token}", "Content-Type": content_type}
        try:
            connection.request(method, path, body=body or None, headers=headers)
            response = connection.getresponse()
            return (
                response.status,
                {k.lower(): v for k, v in response.getheaders()},
                response.read(),
            )
        finally:
            connection.close()

    def post(self, path: str, body: bytes, content_type: str):
        return self.request("POST", path, body, content_type)


def _write_model_root(root: Path) -> Path:
    """Engine layout `<root>/<id>/{asset.bin,manifest.json}` for every model, incl. bench ResNet."""
    for model_id in registry.ENGINE_TORCHSCRIPT + (registry.TENSOR_MODEL,):
        shutil.copytree(registry.ENGINE_MODELS_DIR / model_id, root / model_id)
    resnet = registry.fixtures_dir() / "resnet18" / "resnet18.pt"
    directory = root / registry.BENCH_RESNET
    directory.mkdir()
    shutil.copyfile(resnet, directory / "asset.bin")
    digest = hashlib.sha256(resnet.read_bytes()).hexdigest()
    (directory / "manifest.json").write_text(
        json.dumps(
            {
                "model_id": registry.BENCH_RESNET,
                "digest": f"sha256:{digest}",
                "size_bytes": resnet.stat().st_size,
                "activated_at": 1,
            }
        )
    )
    return root


def _write_registry(path: Path) -> None:
    text = registry.ENGINE_REGISTRY.read_text(encoding="utf-8")
    digest = hashlib.sha256(
        (registry.fixtures_dir() / "resnet18" / "resnet18.pt").read_bytes()
    ).hexdigest()
    labels = ", ".join(f'"{label}"' for label in registry.spec(registry.BENCH_RESNET).labels)
    entry = f"""
[[models]]
id = "{registry.BENCH_RESNET}"
display_name = "Bench ResNet-18 (seeded random weights)"
version = "1.0.0"
task = "classification"
format = "torchscript"
size_bytes = {(registry.fixtures_dir() / "resnet18" / "resnet18.pt").stat().st_size}
content_hash = "sha256:{digest}"
source_url = "https://models.torviello.local/bench-resnet18-1.0.0.pt"
license = "Apache-2.0"
description = "Seeded random-weight ResNet-18 for the competitive benchmark."
backend_requirements = ["cpu"]
input_channels = 3
input_height = 224
input_width = 224
labels = [{labels}]
"""
    path.write_text(text + entry, encoding="utf-8")


@pytest.fixture(scope="session")
def engine(tmp_path_factory: pytest.TempPathFactory):
    work = tmp_path_factory.mktemp("engine")
    root = _write_model_root(work / "models")
    registry_path = work / "model-registry.toml"
    _write_registry(registry_path)
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    libtorch = Path(os.environ.get("LIBTORCH", Path.home() / ".cache/torviello/libtorch/torch"))
    environment = os.environ.copy()
    environment.update(
        {
            "DYLD_LIBRARY_PATH": str(libtorch / "lib"),
            "LD_LIBRARY_PATH": str(libtorch / "lib"),
            "TORCH_PORT": str(port),
            "TORCH_AUTH_JWT_SECRET": SECRET,
            "TORCH_MODEL_ROOT": str(root),
            "TORCH_MODEL_REGISTRY": str(registry_path),
            "TORCH_DATABASE_URL": f"sqlite://{work}/engine.db",
            "TORCH_MAX_LOADED_MODELS": "0",
            "TORCH_RATE_LIMIT_PER_MINUTE": "1000000",
            "TORCH_INTRA_THREADS": "1",
        }
    )
    log = (work / "engine.log").open("wb")
    process = subprocess.Popen(  # noqa: S603
        [str(engine_binary())], cwd=REPO_ROOT, env=environment, stdout=log, stderr=subprocess.STDOUT
    )
    handle = Engine(port, make_jwt(SECRET))
    try:
        deadline = time.time() + 60
        while True:
            try:
                if handle.request("GET", "/health/live")[0] == 200:
                    break
            except OSError:
                pass
            if process.poll() is not None or time.time() > deadline:
                raise RuntimeError(
                    f"engine did not become ready:\n{(work / 'engine.log').read_text()}"
                )
            time.sleep(0.1)
        for model_id in registry.ENGINE_TORCHSCRIPT + (
            registry.TENSOR_MODEL,
            registry.BENCH_RESNET,
        ):
            status, _, body = handle.request("POST", f"/models/{model_id}/load")
            assert status == 202, f"load {model_id}: {status} {body!r}"
        yield handle
    finally:
        process.terminate()
        process.wait(timeout=20)
        log.close()


@pytest.fixture(scope="session", params=["torch", "ort"])
def runtime(request):
    """Both runtimes, one thread, so any difference is the runtime and not the schedule."""
    runtime = TorchRuntime(threads=1) if request.param == "torch" else OrtRuntime(threads=1)
    runtime.kind = request.param
    return runtime


@pytest.fixture(scope="session")
def tolerance(runtime) -> float:
    return TOLERANCE[runtime.kind]
