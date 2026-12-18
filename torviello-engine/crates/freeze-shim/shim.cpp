// Copyright (c) 2026 Torviello.
// The only native code: load a TorchScript file, freeze it (optionally with the
// frozen-graph optimizations: conv/batchnorm and conv/add/mul folding, as
// torch.jit.freeze(optimize_numerics=True) does in Python), save it to another
// file. No logic beyond those calls.
//
// Not optimize_for_inference: on an MKLDNN build (Linux x86) it rewrites ops to
// MKLDNN layout with constants that do not survive save and load, so the file
// it produces cannot be read back. It is for in-process use only.
// Status: 0 ok, 1 load failed, 2 freeze failed, 3 save failed.
#include <torch/csrc/jit/api/module.h>
#include <torch/csrc/jit/passes/freeze_module.h>
#include <torch/csrc/jit/serialization/import.h>

extern "C" int torviello_freeze_file(const char* src, const char* dst, int optimize) {
    torch::jit::Module module;
    try {
        module = torch::jit::load(src, c10::Device(c10::DeviceType::CPU));
    } catch (...) {
        return 1;
    }
    try {
        module.eval();
        module = optimize != 0 ? torch::jit::freeze(module, std::nullopt, true)
                               : torch::jit::freeze_module(module);
    } catch (...) {
        return 2;
    }
    try {
        module.save(dst);
    } catch (...) {
        return 3;
    }
    return 0;
}
