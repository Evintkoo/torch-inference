# Copyright (c) 2026 Torviello.
"""Write tests/fixtures/returns_self.pt: a TorchScript module that loads but
cannot be frozen (its forward returns the module itself, which
torch::jit::freeze_module refuses). Used by freeze_to.rs to reach the shim's
"freeze failed" status. tch cannot script, so the archive is checked in.

Run with the bench environment (torch 2.15.0, the engine's libtorch):
    uv run --project torviello-bench/benchmarks/contenders/_shared \\
        python torviello-engine/crates/freeze-shim/tests/fixtures/make_returns_self.py
"""

from pathlib import Path

import torch


class ReturnsSelf(torch.nn.Module):
    def forward(self, x: torch.Tensor):
        return self


if __name__ == "__main__":
    out = Path(__file__).with_name("returns_self.pt")
    torch.jit.script(ReturnsSelf()).eval().save(str(out))
