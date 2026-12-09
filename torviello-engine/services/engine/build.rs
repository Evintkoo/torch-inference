// Copyright (c) 2026 Torviello.
//! Compile the published `.proto` contract into `prost` types.
//!
//! `protox` is a pure-Rust protobuf compiler, so no `protoc` binary is needed
//! on any host. `bytes` fields become `Bytes`, which decode as zero-copy
//! slices of the request buffer.
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?);
    let root = manifest.join("../../contracts/proto");
    let file = root.join("torviello/v1/inference.proto");
    println!("cargo::rerun-if-changed={}", file.display());
    let descriptors = protox::compile([&file], [&root])?;
    prost_build::Config::new()
        .bytes(["."])
        .enable_type_names()
        .compile_fds(descriptors)?;
    Ok(())
}
