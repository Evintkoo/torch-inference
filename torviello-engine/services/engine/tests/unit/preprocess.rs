// Copyright (c) 2026 Torviello.
//! T-PRE-*: single-pass classify preprocessing (ticket 0060, Task 4; H4, H5,
//! F4). Every output is compared bit for bit with the original code, kept
//! verbatim in `support/reference_preprocess.rs`.
#[path = "../support/alloc_budget.rs"]
mod alloc_budget;
#[path = "../support/fixtures.rs"]
mod fixtures;
#[path = "../support/reference_preprocess.rs"]
mod reference_preprocess;

use allocation_counter::{AllocationInfo, measure};
use image::DynamicImage;
use torviello_engine::AppError;
use torviello_engine::api::classify::decode_image;
use torviello_engine::api::classify::preprocess::{Preprocessor, normalize};
use torviello_engine::runtime::ImageSpec;

fn spec(channels: u32, height: u32, width: u32) -> ImageSpec {
    ImageSpec {
        channels,
        height,
        width,
    }
}

/// The fixture corpus plus odd sizes, noise, and every source colour type.
fn images() -> Vec<DynamicImage> {
    let mut images = fixtures::decoded_corpus();
    for bytes in [
        fixtures::noise_png(37, 53),
        fixtures::noise_png(301, 7),
        fixtures::png(1, 1),
        fixtures::png(500, 333),
        fixtures::jpeg(17, 230),
        fixtures::gray_png(3, 90),
        fixtures::rgba_png(129, 64),
    ] {
        images.push(decode_image(&bytes).expect("decode"));
    }
    images
}

/// Downscale, upscale, same size as a fixture (64x48), single pixel, and
/// non-square targets, for every supported channel count.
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

/// T-PRE-1 (H4): bit-identical to the original for every image and spec.
#[test]
fn t_pre_1_output_is_bit_identical_to_the_original() {
    for image in &images() {
        for spec in specs() {
            let expected = reference_preprocess::normalize(image, spec).expect("reference");
            let actual = normalize(image, spec).expect("normalize");
            assert_eq!(
                bits(&actual),
                bits(&expected),
                "{:?} {}x{} -> {spec:?}",
                image.color(),
                image.width(),
                image.height()
            );
        }
    }
}

/// T-PRE-2 (H4): a batch written into one buffer equals the original per-image
/// outputs concatenated in request order.
#[test]
fn t_pre_2_a_batch_is_the_concatenation_in_order() {
    let images = images();
    for spec in specs() {
        let mut expected = Vec::new();
        for image in &images {
            expected.extend(reference_preprocess::normalize(image, spec).expect("reference"));
        }
        let mut batch = Vec::with_capacity(expected.len());
        let mut preprocessor = Preprocessor::new(spec);
        for image in &images {
            preprocessor.push(image, &mut batch).expect("push");
        }
        assert_eq!(bits(&batch), bits(&expected), "{spec:?}");
    }
}

/// T-PRE-3: an unsupported channel count is refused as before and writes nothing.
#[test]
fn t_pre_3_unsupported_channels_are_refused_and_write_nothing() {
    let image = &images()[0];
    for channels in [0, 2, 5] {
        let mut out = vec![1.0];
        let result = Preprocessor::new(spec(channels, 4, 4)).push(image, &mut out);
        assert!(matches!(result, Err(AppError::BackendUnavailable)));
        assert_eq!(out, vec![1.0]);
        assert!(matches!(
            reference_preprocess::normalize(image, spec(channels, 4, 4)),
            Err(AppError::BackendUnavailable)
        ));
    }
}

/// T-PRE-4 (H5): preprocessing the five fixture images as one batch, buffer
/// included, allocates at most `T_ALLOC` (40% of the frozen baseline count).
#[test]
fn t_pre_4_allocations_are_within_t_alloc() {
    let corpus = fixtures::decoded_corpus();
    for (channels, baseline, _) in alloc_budget::BASELINE {
        let spec = spec(channels, 32, 32);
        let mut total = AllocationInfo::default();
        total += measure(|| {
            let mut batch = Vec::with_capacity(corpus.len() * channels as usize * 32 * 32);
            let mut preprocessor = Preprocessor::new(spec);
            for image in &corpus {
                preprocessor.push(image, &mut batch).expect("push");
            }
            std::hint::black_box(batch);
        });
        let budget = alloc_budget::budget(channels);
        eprintln!(
            "channels {channels}: {} allocations / {} bytes (baseline {baseline}, budget {budget})",
            total.count_total, total.bytes_total
        );
        assert!(
            total.count_total <= budget,
            "H5 violated: channels {channels}: {} allocations over the budget {budget}",
            total.count_total
        );
    }
}
