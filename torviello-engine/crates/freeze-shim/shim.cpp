// Copyright (c) 2026 Torviello.
// The only native code: load a TorchScript file, freeze it (and optionally run
// optimize_for_inference, as torch.jit.freeze and torch.jit.optimize_for_inference
// do in Python), save it to another file. No logic beyond those calls.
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
        module = torch::jit::freeze_module(module);
        if (optimize != 0) {
            module = torch::jit::optimize_for_inference(module);
        }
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
