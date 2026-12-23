# Copyright (c) 2026 Torviello.
"""C0: the Torviello engine release binary (open routes; JWT on for `engine-auth`)."""

from __future__ import annotations

import http.client
import os
from pathlib import Path

from benchlib import engine_assets, levers
from benchlib.contenders.base import (
    Config,
    Handle,
    check_budget,
    free_port,
    spawn,
    terminate,
    wait_live,
)
from benchlib.paths import DEFAULT_CONFIG, REPO_ROOT

BENCH_SECRET = "bench-secret-0123456789-abcdefghijklmnop"  # noqa: S105 (loopback benchmark only)


LIBTORCH_LIB = os.environ.get(
    "BENCH_LIBTORCH_LIB", str(Path.home() / ".cache/torviello/libtorch/torch/lib")
)
QUEUE_WAIT_MS = 2000  # a request waits this long for a permit before a 429


class Engine:
    id = "engine"
    name = "Torviello engine"
    kind = "server"
    role = "subject"
    # A product feature only the engine has: the 2 cores are shared by the requests in flight.
    extra_grid = (Config(2, 2, adaptive=True),)

    def __init__(
        self,
        binary: Path | None = None,
        auth: bool = False,
        variant: str | None = None,
        extra_env: dict[str, str] | None = None,
    ) -> None:
        """`variant` is a lever arm (`levers.REQUIRED_ENV`): the same engine row plus one flag.

        `extra_env` is applied last (the concurrency lane pins its queue limits this way).
        """
        self.variant = variant
        self.extra_env = extra_env or {}
        self.binary = binary or levers.arm_binary(variant)
        self.auth = auth
        self.sheds_when_full = (
            False  # waits up to QUEUE_WAIT_MS for a permit, like the rivals queue
        )
        self.id = "engine-auth" if auth else "engine"
        self.name = "Torviello engine (JWT on)" if auth else "Torviello engine"
        self.role = "extra" if auth else "subject"
        if variant:
            self.id, self.name, self.role = (
                f"engine-{variant}",
                f"Torviello engine ({variant})",
                "accelerator" if variant == "coreml" else "lever",
            )

    def version(self) -> str:
        cargo = (REPO_ROOT / "torviello-engine/services/engine/Cargo.toml").read_text(
            encoding="utf-8"
        )
        line = next(item for item in cargo.splitlines() if item.startswith("version"))
        return line.split("=")[1].strip().strip('"')

    def start(self, workdir: Path, config: Config, models: list[str]) -> Handle:
        check_budget(config)
        port = free_port()
        model_root, registry_path = engine_assets.build(workdir, onnx=self.variant in ("onnx", "coreml"))
        env = {
            "TORCH_CONFIG": str(REPO_ROOT / DEFAULT_CONFIG),
            "TORCH_PORT": str(port),
            "TORCH_MODEL_ROOT": str(model_root),
            "TORCH_MODEL_REGISTRY": str(registry_path),
            "TORCH_MAX_LOADED_MODELS": "0",
            "TORCH_RATE_LIMIT_PER_MINUTE": "1000000000",
            "TORCH_INFERENCE_PERMITS": str(config.workers),
            "TORCH_INTRA_THREADS": str(config.threads),
            "TORCH_ADAPTIVE_THREADS": "true" if config.adaptive else "false",
            "TORCH_INFERENCE_QUEUE_WAIT_MS": str(QUEUE_WAIT_MS),
            "INFERENCE_MAX_QUEUE_DEPTH": "100000",
            "INFERENCE_MAX_BODY_BYTES": str(64 * 1024 * 1024),
            "TORCH_DATABASE_URL": f"sqlite://{workdir}/engine.db",
            "DYLD_LIBRARY_PATH": LIBTORCH_LIB,
            "LD_LIBRARY_PATH": LIBTORCH_LIB,
        }
        env |= levers.arm_env(self.variant, config)
        env["TORCH_AUTH_JWT_SECRET"] = BENCH_SECRET  # noqa: S105
        env |= self.extra_env
        if not self.auth:
            # The engine cannot disable auth. Its documented open-instance setting makes every
            # route public, so no token is verified per request (rivals have no auth either).
            default = (REPO_ROOT / DEFAULT_CONFIG).read_text(encoding="utf-8")
            opened = default.replace("default_public = false", "default_public = true")
            if opened == default:
                raise RuntimeError("default.toml no longer has `default_public = false`")
            (workdir / "open.toml").write_text(opened, encoding="utf-8")
            env["TORCH_CONFIG"] = str(workdir / "open.toml")
        if self.variant == "coreml":
            # Refuse to start or load rather than measure a silent CPU run.
            text = Path(env["TORCH_CONFIG"]).read_text(encoding="utf-8")
            wanted = text.replace("coreml = false", "coreml = true")
            if wanted == text:
                raise RuntimeError("default.toml no longer has `coreml = false`")
            (workdir / "coreml.toml").write_text(wanted, encoding="utf-8")
            env |= {
                "TORCH_CONFIG": str(workdir / "coreml.toml"),
                "TORCH_ACCELERATOR_FALLBACK": "fail",
            }
        process = spawn([str(self.binary)], env, workdir / "engine.log")
        ready = wait_live(port, "/health/live", 30)
        handle = Handle(self.id, port, process, workdir / "engine.log", ready, [])
        if self.auth:
            from benchlib.protocol import make_jwt

            handle.headers["Authorization"] = f"Bearer {make_jwt(BENCH_SECRET)}"
        for model in models:
            self._load(handle, model)
        return handle

    def _load(self, handle: Handle, model: str) -> None:
        headers = {}
        if self.auth:
            from benchlib.protocol import make_jwt

            headers["Authorization"] = f"Bearer {make_jwt(BENCH_SECRET)}"
        connection = http.client.HTTPConnection("127.0.0.1", handle.port, timeout=30)
        try:
            connection.request("POST", f"/models/{model}/load", headers=headers)
            status = connection.getresponse().status
        finally:
            connection.close()
        if status != 202:
            raise RuntimeError(f"engine refused to load {model}: {status}")

    def stop(self, handle: Handle) -> None:
        terminate(handle.process)
