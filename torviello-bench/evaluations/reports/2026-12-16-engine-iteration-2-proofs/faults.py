# Copyright (c) 2026 Torviello.
"""F3/F4 end to end against a real engine at debug log level: after a settled reload, flip one byte in place (length kept)
and load again (F3); then restore the old mtime and load again (F4). Both must re-hash and answer 409; the log must show
asset_digest (not asset_digest_reused) for them, and TORCH_DIGEST_CACHE=false must re-hash every load (FR-4)."""

import json
import os
import sys
import tempfile
import time
from pathlib import Path

from benchlib.process_eval import run as R


def emit(*parts: object, flush: bool = False) -> None:
    """CLI output: one line on stdout (a recorded driver script, not a service)."""
    sys.stdout.write(" ".join(str(part) for part in parts) + "\n")
    if flush:
        sys.stdout.flush()



lib = str(Path.home() / ".cache/torviello/libtorch/torch/lib")


def events(log):
    return [
        json.loads(line)["fields"]["event"]
        for line in Path(log).read_text().splitlines()
        if '"event":"asset_digest' in line
    ]


def session(binary, env, flip):
    root = Path(tempfile.mkdtemp(prefix="faults-"))
    eng = R.start_engine(
        Path(binary), root / "main", lib, {"RUST_LOG": "torviello_engine=debug", **env}
    )
    c = R.Http(eng.port)
    H = eng.headers
    time.sleep(3)
    m = "bench-resnet18"
    out = {}
    asset = root / "main" / "models" / m / "asset.bin"
    for _ in range(3):
        c.call("POST", f"/models/{m}/load", headers=H)
        c.call("POST", f"/models/{m}/unload", headers=H)
    out["warm"] = events(root / "main" / "engine.log")  # the three warm-up loads
    if flip:
        st = asset.stat()
        mark = len(events(root / "main" / "engine.log"))
        with open(asset, "r+b") as f:
            f.seek(4096)
            b = f.read(1)
            f.seek(4096)
            f.write(bytes([b[0] ^ 1]))
        s3, _ = c.call("POST", f"/models/{m}/load", headers=H)
        out["F3"] = (s3, events(root / "main" / "engine.log")[mark:])
        mark = len(events(root / "main" / "engine.log"))
        os.utime(asset, ns=(st.st_atime_ns, st.st_mtime_ns))
        s4, _ = c.call("POST", f"/models/{m}/load", headers=H)
        out["F4"] = (s4, events(root / "main" / "engine.log")[mark:])
    R.terminate(eng.process)
    return out


b = sys.argv[1]
emit("flip:", session(b, {}, True))
emit("flag off, 3 reloads:", session(b, {"TORCH_DIGEST_CACHE": "false"}, False))
emit("flag on, 3 reloads:", session(b, {}, False))
