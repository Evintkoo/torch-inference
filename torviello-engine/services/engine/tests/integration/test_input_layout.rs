// Copyright (c) 2026 Torviello.
#![cfg(feature = "torchscript")]
//! T-C6-3, T-C6-4: `inference_input_layout = channels_last` on the real
//! `TorchScript` model (ticket 0065, C6, Task 2). Real engine state and the
//! bundled classifier; the default layout is the reference.
#[path = "../support/engine_config.rs"]
mod engine_config;
#[path = "../support/fixtures.rs"]
mod fixtures;
#[path = "../support/fixtures_encode.rs"]
mod fixtures_encode;

use axum::body::Bytes;
use torviello_engine::api::classify::prepared::{infer_prepared, prepare_images, prepare_with};
use torviello_engine::api::{AppState, build_state};
use torviello_engine::runtime::layout::InputLayout;
use torviello_engine::runtime::{TensorInput, TensorOutput};

const MODEL: &str = "engine-demo-torchscript";
/// Relative tolerance of the parity gate (`T_PARITY`).
const T_PARITY: f32 = 5e-5;

async fn engine(layout: InputLayout) -> AppState {
    let mut config = engine_config::config();
    config.inference_input_layout = layout;
    let state = build_state(config).expect("state");
    state.models.load(MODEL).await.expect("load");
    state
}

fn images() -> Vec<Bytes> {
    assert_eq!(
        fixtures::decoded_corpus().len(),
        5,
        "the shared fixture set"
    );
    [
        fixtures::png(64, 48),
        fixtures::jpeg(96, 96),
        fixtures::gray_png(40, 40),
        fixtures::rgba_png(33, 21),
        fixtures::png(500, 333),
    ]
    .into_iter()
    .map(Bytes::from)
    .collect()
}

fn logits(state: &AppState, images: &[Bytes]) -> TensorOutput {
    let guard = state.models.acquire(MODEL).expect("guard");
    let prepared = prepare_images(&guard, images).expect("prepare");
    guard
        .infer(TensorInput {
            data: &prepared.data,
            shape: &prepared.shape,
        })
        .expect("infer")
}

#[tokio::test]
async fn t_c6_3_the_default_layout_is_the_original_path_bit_for_bit() {
    let state = engine(InputLayout::Nchw).await;
    let guard = state.models.acquire(MODEL).expect("guard");
    assert_eq!(guard.input_layout(), InputLayout::Nchw);
    let images = images();
    let original = prepare_with(guard.image_spec().expect("spec"), &images).expect("original");
    let want = guard
        .infer(TensorInput {
            data: &original.data,
            shape: &original.shape,
        })
        .expect("infer");
    let got = logits(&state, &images);
    let bits = |values: &[f32]| values.iter().map(|v| v.to_bits()).collect::<Vec<_>>();
    assert_eq!(bits(&got.data), bits(&want.data));
    assert_eq!(got.shape, want.shape);
}

#[tokio::test]
async fn t_c6_4_channels_last_matches_the_default_within_t_parity() {
    let reference = engine(InputLayout::Nchw).await;
    let state = engine(InputLayout::ChannelsLast).await;
    let guard = state.models.acquire(MODEL).expect("guard");
    assert_eq!(guard.input_layout(), InputLayout::ChannelsLast);
    let images = images();
    let (want, got) = (logits(&reference, &images), logits(&state, &images));
    assert_eq!(got.shape, want.shape);
    let scale = want
        .data
        .iter()
        .fold(0.0_f32, |m, v| m.max(v.abs()))
        .max(f32::MIN_POSITIVE);
    let worst = got
        .data
        .iter()
        .zip(&want.data)
        .fold(0.0_f32, |m, (a, b)| m.max((a - b).abs()));
    assert!(
        worst / scale <= T_PARITY,
        "relative error {}",
        worst / scale
    );
    let prepared = prepare_images(&guard, &images).expect("prepare");
    let ranked = infer_prepared(&guard, &prepared, 5).expect("rank");
    let base_guard = reference.models.acquire(MODEL).expect("guard");
    let base = infer_prepared(
        &base_guard,
        &prepare_images(&base_guard, &images).expect("p"),
        5,
    )
    .expect("rank");
    for (a, b) in ranked.iter().zip(&base) {
        let labels = |c: &torviello_engine::api::classify::Classification| {
            c.predictions
                .iter()
                .map(|p| p.label.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(labels(a), labels(b), "same ranking");
    }
}
