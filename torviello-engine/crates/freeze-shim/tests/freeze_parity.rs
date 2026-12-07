// Copyright (c) 2026 Torviello.
//! T-CUST-1 for C5: the frozen and the frozen+optimized module answer within a
//! relative 5e-5 of the plain one on a 12-image corpus (real bench ResNet-18).
//! Both sides run through tch, so this only builds with the `parity` feature.
#![cfg(shim_native)]
use std::path::{Path, PathBuf};

use tch::{CModule, Device, Kind, Tensor, no_grad};
use torviello_freeze_shim::freeze_to;

const GATE: f64 = 5e-5;

/// The shipped asset (already frozen, so a freeze must not change it) and the
/// traced channels-last export (not frozen, so freezing really rewrites it).
fn resnet(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../torviello-bench/benchmarks/fixtures/models/resnet18")
        .join(file)
}

/// 12 images: flat black, grey, white, then nine seeded noise images.
fn corpus() -> Vec<Tensor> {
    let mut images = vec![
        Tensor::zeros([1, 3, 224, 224], (Kind::Float, Device::Cpu)),
        Tensor::full([1, 3, 224, 224], 0.5, (Kind::Float, Device::Cpu)),
        Tensor::ones([1, 3, 224, 224], (Kind::Float, Device::Cpu)),
    ];
    for seed in 1..=9 {
        tch::manual_seed(seed);
        images.push(Tensor::randn([1, 3, 224, 224], (Kind::Float, Device::Cpu)));
    }
    images
}

fn logits(module: &CModule, images: &[Tensor]) -> Vec<Tensor> {
    no_grad(|| {
        images
            .iter()
            .map(|x| module.forward_ts(&[x.shallow_clone()]).expect("forward"))
            .collect()
    })
}

fn max_relative_error(plain: &[Tensor], other: &[Tensor]) -> f64 {
    plain
        .iter()
        .zip(other)
        .map(|(a, b)| {
            (a - b).abs().max().double_value(&[]) / a.abs().max().double_value(&[]).max(1e-6)
        })
        .fold(0.0, f64::max)
}

fn check(file: &str, optimize: bool, name: &str) {
    let dir = std::env::temp_dir().join(format!("freeze-parity-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let dst = dir.join("m.pt");
    freeze_to(&resnet(file), &dst, optimize).expect("freeze");
    let mut plain = CModule::load(resnet(file)).expect("plain");
    plain.set_eval();
    let mut frozen = CModule::load(&dst).expect("frozen");
    frozen.set_eval();
    let images = corpus();
    assert_eq!(images.len(), 12);
    let (a, b) = (logits(&plain, &images), logits(&frozen, &images));
    let error = max_relative_error(&a, &b);
    println!("{name}: max relative error {error:e}");
    assert!(error < GATE, "{name}: max relative error {error} >= {GATE}");
    // The instrument can fail: a perturbed output must exceed the gate.
    let tampered: Vec<Tensor> = b.iter().map(|t| t + 1e-2).collect();
    assert!(max_relative_error(&a, &tampered) > GATE, "gate cannot fail");
}

#[test]
fn frozen_matches_plain_within_the_gate() {
    check("resnet18.pt", false, "shipped-frozen");
    check("resnet18.channels_last_traced.pt", false, "traced-frozen");
}

#[test]
fn frozen_and_optimized_matches_plain_within_the_gate() {
    check("resnet18.pt", true, "shipped-optimized");
    check("resnet18.channels_last_traced.pt", true, "traced-optimized");
}
