// Copyright (c) 2026 Torviello.
//! T-PREP-1, T-PREP-3, T-PREP-4 (request level), T-PREP-5, T-LOG-2: the
//! classify path split into prepare and infer, and the flag that moves
//! prepare outside the inference permit (ticket 0065, L8, FR-8.1, FR-8.2).
//! Real model, real engine state, real clock; nothing is simulated.
#[path = "../support/alloc_budget.rs"]
mod alloc_budget;
#[path = "../support/fixtures.rs"]
mod fixtures;
#[path = "../support/fixtures_encode.rs"]
mod fixtures_encode;
#[path = "../support/reference_preprocess.rs"]
mod reference_preprocess;

use allocation_counter::measure;
use axum::body::Bytes;
use torviello_engine::AppError;
use torviello_engine::api::classify::decode_image;
use torviello_engine::api::classify::prepared::{prepare_with, prepare_with_layout};
use torviello_engine::api::classify::preprocess::Preprocessor;
use torviello_engine::runtime::ImageSpec;
use torviello_engine::runtime::layout::InputLayout;

fn spec(channels: u32, height: u32, width: u32) -> ImageSpec {
    ImageSpec {
        channels,
        height,
        width,
    }
}

/// The 5 encoded fixtures x the odd sizes: 12 images covering every layout.
fn corpus() -> Vec<Bytes> {
    [
        fixtures::png(64, 48),
        fixtures::jpeg(96, 96),
        fixtures::gray_png(40, 40),
        fixtures::rgba_png(33, 21),
        fixtures::png(32, 32),
        fixtures::png(1, 1),
        fixtures::png(500, 333),
        fixtures::jpeg(17, 230),
        fixtures::gray_png(3, 90),
        fixtures::rgba_png(129, 64),
        fixtures::png(301, 7),
        fixtures::png(37, 53),
    ]
    .into_iter()
    .map(Bytes::from)
    .collect()
}

/// 18 specs: three channel counts x six sizes.
fn specs() -> Vec<ImageSpec> {
    let mut specs = Vec::new();
    for channels in [1, 3, 4] {
        for (height, width) in [(32, 32), (224, 224), (48, 64), (1, 1), (5, 7), (64, 3)] {
            specs.push(spec(channels, height, width));
        }
    }
    specs
}

fn bits(values: &[f32]) -> Vec<u32> {
    values.iter().map(|value| value.to_bits()).collect()
}

/// T-PREP-1: the prepared tensor is bit-identical to the original code's
/// (kept verbatim in `support/reference_preprocess.rs`), one image at a time
/// and as one batch, for every image and spec.
#[test]
fn t_prep_1_the_prepared_tensor_is_bit_identical_to_the_original() {
    let corpus = corpus();
    for spec in specs() {
        let mut expected = Vec::new();
        for image in &corpus {
            let decoded = decode_image(image).expect("decode");
            expected.extend(reference_preprocess::normalize(&decoded, spec).expect("reference"));
        }
        let prepared = prepare_with(spec, &corpus).expect("prepare");
        assert_eq!(bits(&prepared.data), bits(&expected), "{spec:?}");
        assert_eq!(prepared.rows, corpus.len());
        assert_eq!(
            prepared.shape,
            [
                i64::try_from(corpus.len()).expect("rows"),
                i64::from(spec.channels),
                i64::from(spec.height),
                i64::from(spec.width)
            ]
        );
        let single = prepare_with(spec, &corpus[..1]).expect("single");
        assert_eq!(single.rows, 1);
        assert_eq!(single.shape[0], 1);
    }
}

/// T-PREP-1: errors are the original errors (corrupt bytes, unsupported channels).
#[test]
fn t_prep_1_errors_match_the_original() {
    let corrupt = [Bytes::from_static(b"not an image")];
    assert!(matches!(
        prepare_with(spec(3, 4, 4), &corrupt),
        Err(AppError::InvalidInput)
    ));
    let one = [Bytes::from(fixtures::png(8, 8))];
    assert!(matches!(
        prepare_with(spec(2, 4, 4), &one),
        Err(AppError::BackendUnavailable)
    ));
}

/// T-PREP-5 (FR-8.2, M15): splitting prepare from infer adds no allocation.
/// `prepare_with` allocates exactly what the original inline sequence did
/// (decode, push into one buffer, build the shape), per channel count, and the
/// frozen 0060 baselines in `support/alloc_budget.rs` stay untouched.
#[test]
fn t_prep_5_prepare_allocates_exactly_what_the_original_sequence_did() {
    assert_eq!(
        alloc_budget::BASELINE,
        [(1, 44, 186_413), (3, 74, 402_183), (4, 84, 448_628)],
        "the frozen 0060 baseline is never edited"
    );
    let corpus = corpus();
    assert_eq!(
        fixtures::decoded_corpus().len(),
        5,
        "the shared fixture set"
    );
    for channels in [1, 3, 4] {
        let spec = spec(channels, 32, 32);
        let original = measure(|| {
            let mut input = Vec::with_capacity(
                corpus.len() * channels as usize * spec.height as usize * spec.width as usize,
            );
            let mut preprocessor = Preprocessor::new(spec);
            for image in &corpus {
                preprocessor
                    .push(&decode_image(image).expect("decode"), &mut input)
                    .expect("push");
            }
            let batch = i64::try_from(corpus.len()).expect("rows");
            let shape = [batch, i64::from(channels), 32, 32];
            std::hint::black_box((input, shape));
        });
        let split = measure(|| {
            std::hint::black_box(prepare_with(spec, &corpus).expect("prepare"));
        });
        assert_eq!(
            (split.count_total, split.bytes_total),
            (original.count_total, original.bytes_total),
            "channels {channels}: the split changed the allocations"
        );
    }
}

/// T-C6-1 (ticket 0065, C6): the channels-last tensor is the default tensor
/// with its axes moved, value for value and bit for bit, for every image and
/// spec; its logical shape stays NCHW, and the default layout is `prepare_with`.
#[test]
fn t_c6_1_channels_last_is_the_default_tensor_permuted_bit_for_bit() {
    let corpus = corpus();
    for spec in specs() {
        let nchw = prepare_with(spec, &corpus).expect("default");
        let same = prepare_with_layout(spec, InputLayout::Nchw, &corpus).expect("nchw");
        assert_eq!(
            bits(&same.data),
            bits(&nchw.data),
            "{spec:?}: default layout"
        );
        let nhwc = prepare_with_layout(spec, InputLayout::ChannelsLast, &corpus).expect("nhwc");
        assert_eq!((nhwc.shape, nhwc.rows), (nchw.shape, nchw.rows), "{spec:?}");
        let (c, h, w) = (
            spec.channels as usize,
            spec.height as usize,
            spec.width as usize,
        );
        assert_eq!(nhwc.data.len(), nchw.data.len());
        for image in 0..corpus.len() {
            for channel in 0..c {
                for y in 0..h {
                    for x in 0..w {
                        let want = nchw.data[((image * c + channel) * h + y) * w + x];
                        let got = nhwc.data[((image * h + y) * w + x) * c + channel];
                        assert_eq!(
                            got.to_bits(),
                            want.to_bits(),
                            "{spec:?} {image} {channel} {y} {x}"
                        );
                    }
                }
            }
        }
    }
}

/// T-C6-1: a layout of channels-last does not change which inputs are refused.
#[test]
fn t_c6_1_channels_last_refuses_what_the_default_refuses() {
    let corrupt = [Bytes::from_static(b"not an image")];
    assert!(matches!(
        prepare_with_layout(spec(3, 4, 4), InputLayout::ChannelsLast, &corrupt),
        Err(AppError::InvalidInput)
    ));
    let one = [Bytes::from(fixtures::png(8, 8))];
    assert!(matches!(
        prepare_with_layout(spec(2, 4, 4), InputLayout::ChannelsLast, &one),
        Err(AppError::BackendUnavailable)
    ));
}

/// T-C6-2 (0060 budget): writing channels-last allocates exactly what the
/// default layout allocates, so the frozen 0060 baselines carry over.
#[test]
fn t_c6_2_channels_last_allocates_exactly_what_the_default_layout_does() {
    let corpus = corpus();
    for channels in [1, 3, 4] {
        let spec = spec(channels, 32, 32);
        let default = measure(|| {
            std::hint::black_box(prepare_with(spec, &corpus).expect("prepare"));
        });
        let channels_last = measure(|| {
            std::hint::black_box(
                prepare_with_layout(spec, InputLayout::ChannelsLast, &corpus).expect("prepare"),
            );
        });
        assert_eq!(
            (channels_last.count_total, channels_last.bytes_total),
            (default.count_total, default.bytes_total),
            "channels {channels}"
        );
    }
}
