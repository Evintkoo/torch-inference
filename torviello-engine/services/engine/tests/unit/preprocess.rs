// Copyright (c) 2026 Torviello.
//! T-PRE-*: single-pass classify preprocessing (ticket 0060, Task 4; H4, H5,
//! F4). Every output is compared bit for bit with the original code, kept
//! verbatim in `support/reference_preprocess.rs`.
#[path = "../support/alloc_budget.rs"]
mod alloc_budget;
#[path = "../support/alloc_limit.rs"]
mod alloc_limit;
#[path = "../support/fixtures.rs"]
mod fixtures;
#[path = "../support/fixtures_encode.rs"]
mod fixtures_encode;
#[path = "../support/fixtures_noise.rs"]
mod fixtures_noise;
#[path = "../support/reference_preprocess.rs"]
mod reference_preprocess;

use allocation_counter::{AllocationInfo, measure};
use image::DynamicImage;
use torviello_engine::AppError;
use torviello_engine::api::classify::decode_image;
use torviello_engine::api::classify::preprocess::{Preprocessor, normalize, with_scratch};
use torviello_engine::runtime::ImageSpec;
use torviello_engine::runtime::layout::InputLayout;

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
        fixtures_noise::noise_png(37, 53),
        fixtures_noise::noise_png(301, 7),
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
        let budget = alloc_limit::budget(channels);
        assert!(
            total.count_total <= budget,
            "H5 violated: channels {channels}: {} allocations / {} bytes over the budget {budget} (baseline {baseline})",
            total.count_total,
            total.bytes_total
        );
    }
}

/// Run `check` on a thread of its own, so the thread-local scratch starts empty.
fn on_fresh_thread(check: impl FnOnce() + Send + 'static) {
    std::thread::spawn(check).join().expect("check thread");
}

fn through_scratch(spec: ImageSpec, layout: InputLayout, image: &DynamicImage) -> Vec<f32> {
    let mut out = Vec::new();
    with_scratch(spec, layout, |preprocessor| {
        preprocessor.push(image, &mut out)
    })
    .expect("push");
    out
}

/// T-PRE-5: batches through the thread's scratch, back to back with the same
/// spec, another spec, another layout and another width, always equal the original.
#[test]
fn t_pre_5_reused_scratch_stays_bit_identical_to_the_original() {
    on_fresh_thread(|| {
        let images = images();
        for spec in specs() {
            for _ in 0..2 {
                for image in &images {
                    let expected = reference_preprocess::normalize(image, spec).expect("reference");
                    let actual = through_scratch(spec, InputLayout::Nchw, image);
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
    });
}

/// T-PRE-6: channels-last is the same values moved, and switching layout on
/// the same spec replaces the scratch rather than reusing the other layout's.
#[test]
fn t_pre_6_layout_changes_replace_the_scratch_and_keep_the_values() {
    on_fresh_thread(|| {
        let target = spec(3, 24, 20);
        let image = &images()[0];
        let expected = reference_preprocess::normalize(image, target).expect("reference");
        let plane = 24 * 20;
        let transposed: Vec<f32> = (0..plane)
            .flat_map(|pixel| (0..3).map(move |channel| (channel, pixel)))
            .map(|(channel, pixel)| expected[channel * plane + pixel])
            .collect();
        for _ in 0..2 {
            let first_last = through_scratch(target, InputLayout::ChannelsLast, image);
            assert_eq!(bits(&first_last), bits(&transposed));
            let first_first = through_scratch(target, InputLayout::Nchw, image);
            assert_eq!(bits(&first_first), bits(&expected));
        }
    });
}

/// T-PRE-7: images of the same width back to back reuse the horizontal weights
/// and still match; a width change after a cached width recomputes them.
#[test]
fn t_pre_7_same_width_reuses_weights_and_a_new_width_recomputes() {
    let target = spec(3, 32, 32);
    let widths_and_heights = [(40, 40), (40, 90), (40, 7), (55, 40), (40, 40), (55, 3)];
    let mut preprocessor = Preprocessor::new(target);
    for (width, height) in widths_and_heights {
        let image = decode_image(&fixtures::png(width, height)).expect("decode");
        let expected = reference_preprocess::normalize(&image, target).expect("reference");
        let mut out = Vec::new();
        preprocessor.push(&image, &mut out).expect("push");
        assert_eq!(bits(&out), bits(&expected), "{width}x{height}");
    }
}

/// T-PRE-8: `serves` names the exact spec and layout, and a trimmed
/// preprocessor (everything over the cap released) still produces the original's output.
#[test]
fn t_pre_8_serves_is_exact_and_trim_never_changes_the_output() {
    let target = spec(3, 16, 16);
    let mut preprocessor = Preprocessor::with_layout(target, InputLayout::Nchw);
    assert!(preprocessor.serves(target, InputLayout::Nchw));
    assert!(!preprocessor.serves(target, InputLayout::ChannelsLast));
    assert!(!preprocessor.serves(spec(1, 16, 16), InputLayout::Nchw));
    assert!(!preprocessor.serves(spec(3, 16, 17), InputLayout::Nchw));
    let image = &images()[0];
    let expected = reference_preprocess::normalize(image, target).expect("reference");
    for cap in [usize::MAX, 0, 0, usize::MAX] {
        let mut out = Vec::new();
        preprocessor.push(image, &mut out).expect("push");
        assert_eq!(bits(&out), bits(&expected), "cap {cap}");
        preprocessor.trim(cap);
    }
}

/// T-PRE-9: an image with no pixels resizes to zeros, like the original.
#[test]
fn t_pre_9_an_empty_image_is_all_zeros_like_the_original() {
    let target = spec(3, 4, 4);
    for empty in [DynamicImage::new_rgb8(0, 0), DynamicImage::new_rgb8(0, 9)] {
        let expected = reference_preprocess::normalize(&empty, target).expect("reference");
        let actual = normalize(&empty, target).expect("normalize");
        assert_eq!(bits(&actual), bits(&expected));
        assert_eq!(actual, vec![0.0; 48]);
    }
}
