// Copyright (c) 2026 Torviello.
//! Compile the published `.proto` contract into `prost` types.
//!
//! `protox` is a pure-Rust protobuf compiler, so no `protoc` binary is needed
//! on any host. `bytes` fields become `Bytes`, which decode as zero-copy
//! slices of the request buffer.
use std::path::PathBuf;
use std::process::Command;

/// ONNX Runtime's prebuilt static library on macOS carries `CoreML` objects that call
/// `___isPlatformVersionAtLeast`, which lives in clang's runtime library. Rust links
/// with `-nodefaultlibs`, so without this the final link fails with an undefined
/// symbol. Ask the compiler where its runtime is rather than hard-coding a path.
fn link_clang_runtime() {
    let resource_dir = Command::new("clang")
        .arg("--print-resource-dir")
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned());
    match resource_dir {
        Some(dir) if !dir.is_empty() => {
            println!("cargo::rustc-link-search=native={dir}/lib/darwin");
            println!("cargo::rustc-link-lib=static=clang_rt.osx");
        }
        _ => println!(
            "cargo::warning=clang not found: the onnx feature may fail to link on macOS (missing clang_rt.osx)"
        ),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?);
    let root = manifest.join("../../contracts/proto");
    let file = root.join("torviello/v1/inference.proto");
    println!("cargo::rerun-if-changed={}", file.display());
    let descriptors = protox::compile([&file], [&root])?;
    if std::env::var_os("CARGO_FEATURE_ONNX").is_some()
        && std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos")
    {
        link_clang_runtime();
    }
    prost_build::Config::new()
        .bytes(["."])
        .enable_type_names()
        .compile_fds(descriptors)?;
    Ok(())
}
