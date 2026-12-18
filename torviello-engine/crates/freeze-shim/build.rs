// Copyright (c) 2026 Torviello.
//! Compiles shim.cpp against the libtorch in `LIBTORCH`, the same variable tch
//! reads. Without it nothing native is built and `freeze_to` answers
//! `Unavailable`: the workspace still builds on a machine with no libtorch.
use std::path::PathBuf;

fn main() {
    println!("cargo::rustc-check-cfg=cfg(shim_native)");
    println!("cargo::rerun-if-changed=shim.cpp");
    println!("cargo::rerun-if-env-changed=LIBTORCH");
    let Some(root) = std::env::var_os("LIBTORCH").map(PathBuf::from) else {
        println!(
            "cargo::warning=LIBTORCH is not set; freeze-shim is built without its native part"
        );
        return;
    };
    let include = root.join("include");
    let lib = root.join("lib");
    assert!(
        include.join("torch/csrc/jit/api/module.h").is_file(),
        "LIBTORCH={} has no torch headers",
        root.display()
    );
    cc::Build::new()
        .cpp(true)
        .std("c++20")
        .file("shim.cpp")
        .include(&include)
        .include(include.join("torch/csrc/api/include"))
        .warnings(false)
        .compile("torviello_freeze_shim");
    println!("cargo::rustc-link-search=native={}", lib.display());
    // The shim's own test binaries load libtorch at run time: record where it
    // is, so they run without DYLD_LIBRARY_PATH / LD_LIBRARY_PATH.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        println!("cargo::rustc-link-arg=-Wl,-rpath,{}", lib.display());
    }
    for name in ["torch_cpu", "torch", "c10"] {
        println!("cargo::rustc-link-lib=dylib={name}");
    }
    println!("cargo::rustc-cfg=shim_native");
}
