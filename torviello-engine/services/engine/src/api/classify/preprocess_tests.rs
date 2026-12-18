// Copyright (c) 2026 Torviello.
//! Scratch reuse, trimming and the per-width weight cache of [`Preprocessor`],
//! checked on its private buffers and bit for bit against `image`'s own resize.
use image::imageops::FilterType;
use image::{DynamicImage, Rgb, RgbImage};

use super::*;

fn spec(channels: u32, height: u32, width: u32) -> ImageSpec {
    ImageSpec {
        channels,
        height,
        width,
    }
}

fn image(width: u32, height: u32) -> DynamicImage {
    DynamicImage::ImageRgb8(RgbImage::from_fn(width, height, |x, y| {
        Rgb([
            u8::try_from((x * 31 + y * 7) % 256).unwrap_or(0),
            u8::try_from((x * 5 + y * 11) % 256).unwrap_or(0),
            u8::try_from((x * 13 + y * 3) % 256).unwrap_or(0),
        ])
    }))
}

/// `image`'s own Triangle resize, channel-first and scaled to `[0, 1]`.
fn expected(image: &DynamicImage, spec: ImageSpec) -> Vec<f32> {
    let resized = image::imageops::resize(
        &image.to_rgb8(),
        spec.width,
        spec.height,
        FilterType::Triangle,
    );
    (0..3)
        .flat_map(|channel| {
            resized
                .pixels()
                .map(|pixel| f32::from(pixel[channel]) / 255.0)
                .collect::<Vec<_>>()
        })
        .collect()
}

fn bits(values: &[f32]) -> Vec<u32> {
    values.iter().map(|value| value.to_bits()).collect()
}

fn pushed(preprocessor: &mut Preprocessor, image: &DynamicImage) -> Vec<f32> {
    let mut out = Vec::new();
    preprocessor.push(image, &mut out).expect("push");
    out
}

#[test]
fn serves_only_the_spec_and_layout_it_was_built_for() {
    let base = spec(3, 4, 4);
    let preprocessor = Preprocessor::with_layout(base, InputLayout::Nchw);
    assert!(preprocessor.serves(base, InputLayout::Nchw));
    assert!(!preprocessor.serves(spec(1, 4, 4), InputLayout::Nchw));
    assert!(!preprocessor.serves(spec(3, 5, 4), InputLayout::Nchw));
    assert!(!preprocessor.serves(spec(3, 4, 5), InputLayout::Nchw));
    assert!(!preprocessor.serves(base, InputLayout::ChannelsLast));
}

#[test]
fn trim_releases_only_buffers_over_the_cap() {
    let target = spec(3, 4, 4);
    let source = image(8, 8);
    let mut preprocessor = Preprocessor::new(target);
    let first = pushed(&mut preprocessor, &source);
    let (columns, taps) = (
        preprocessor.columns.capacity(),
        preprocessor.taps.capacity(),
    );
    assert!(columns > taps && taps > 0, "{columns} {taps}");

    preprocessor.trim(columns);
    assert_eq!(preprocessor.columns.capacity(), columns);
    assert_eq!(preprocessor.span_key, Some((8, 4)));

    preprocessor.trim(taps);
    assert_eq!(
        preprocessor.columns.capacity(),
        0,
        "columns are over the cap"
    );
    assert_eq!(preprocessor.taps.capacity(), taps, "taps are not");
    assert_eq!(preprocessor.span_key, Some((8, 4)));

    preprocessor.trim(taps - 1);
    assert_eq!(preprocessor.taps.capacity(), 0);
    assert!(preprocessor.spans.is_empty());
    assert_eq!(preprocessor.span_key, None);

    let again = pushed(&mut preprocessor, &source);
    assert_eq!(bits(&again), bits(&first));
    assert_eq!(bits(&again), bits(&expected(&source, target)));
}

#[test]
fn images_of_one_width_share_weights_and_a_width_change_recomputes_them() {
    let target = spec(3, 4, 4);
    let mut preprocessor = Preprocessor::new(target);
    let square = image(8, 8);
    pushed(&mut preprocessor, &square);
    let taps = preprocessor.taps.clone();
    let taps_at = preprocessor.taps.as_ptr();

    let tall = image(8, 12);
    let out = pushed(&mut preprocessor, &tall);
    assert_eq!(bits(&out), bits(&expected(&tall, target)));
    assert_eq!(preprocessor.span_key, Some((8, 4)));
    assert_eq!(preprocessor.taps, taps, "same width, same weights");
    assert_eq!(preprocessor.taps.as_ptr(), taps_at, "and not rebuilt");

    let wide = image(10, 8);
    let out = pushed(&mut preprocessor, &wide);
    assert_eq!(bits(&out), bits(&expected(&wide, target)));
    assert_eq!(preprocessor.span_key, Some((10, 4)));
    assert_ne!(preprocessor.taps, taps, "a new width has new weights");
}

#[test]
fn an_empty_image_yields_zeros_and_leaves_the_weights_alone() {
    let mut preprocessor = Preprocessor::new(spec(3, 2, 2));
    for empty in [DynamicImage::new_rgb8(0, 5), DynamicImage::new_rgb8(5, 0)] {
        assert_eq!(pushed(&mut preprocessor, &empty), vec![0.0; 12]);
    }
    assert_eq!(preprocessor.span_key, None);
}

/// Run `check` on a thread of its own, so the thread-local scratch starts empty.
fn on_fresh_thread(check: impl FnOnce() + Send + 'static) {
    std::thread::spawn(check).join().expect("check thread");
}

fn peek<T>(read: impl FnOnce(&Preprocessor) -> T) -> T {
    SCRATCH.with_borrow(|slot| read(slot.as_ref().expect("scratch kept")))
}

#[test]
fn scratch_is_reused_for_the_same_input_and_replaced_for_another() {
    on_fresh_thread(|| {
        let base = spec(3, 4, 4);
        let source = image(8, 8);
        let first = with_scratch(base, InputLayout::Nchw, |p| {
            assert_eq!(p.span_key, None, "a new thread starts empty");
            Ok(pushed(p, &source))
        })
        .expect("first");
        assert_eq!(bits(&first), bits(&expected(&source, base)));

        let second = with_scratch(base, InputLayout::Nchw, |p| {
            assert_eq!(p.span_key, Some((8, 4)), "same spec reuses the scratch");
            Ok(pushed(p, &source))
        })
        .expect("second");
        assert_eq!(bits(&second), bits(&first));

        let other_spec = spec(3, 6, 4);
        let third = with_scratch(other_spec, InputLayout::Nchw, |p| {
            assert_eq!(p.span_key, None, "another spec replaces it");
            Ok(pushed(p, &source))
        })
        .expect("third");
        assert_eq!(bits(&third), bits(&expected(&source, other_spec)));

        with_scratch(other_spec, InputLayout::ChannelsLast, |p| {
            assert_eq!(p.span_key, None, "another layout replaces it");
            Ok(())
        })
        .expect("fourth");
        assert!(peek(|p| p.serves(other_spec, InputLayout::ChannelsLast)));
    });
}

#[test]
fn a_batch_over_the_cap_releases_its_scratch_and_a_small_one_keeps_it() {
    on_fresh_thread(|| {
        let target = spec(3, 224, 224);
        // 7000 x 3 x 224 floats of vertical-pass output: over the 4 Mi cap.
        let huge = image(7000, 2);
        let out = with_scratch(target, InputLayout::Nchw, |p| Ok(pushed(p, &huge))).expect("huge");
        assert_eq!(bits(&out), bits(&expected(&huge, target)));
        assert_eq!(peek(|p| p.columns.capacity()), 0);

        let small = image(64, 48);
        with_scratch(target, InputLayout::Nchw, |p| Ok(pushed(p, &small))).expect("small");
        assert!(peek(|p| p.columns.capacity()) > 0);
        assert!(peek(|p| p.columns.capacity()) <= MAX_RETAINED_SCRATCH);
    });
}

#[test]
fn a_failed_batch_still_trims_and_reports_its_error() {
    on_fresh_thread(|| {
        let result = with_scratch(spec(2, 4, 4), InputLayout::Nchw, |p| {
            p.push(&image(8, 8), &mut Vec::new())
        });
        assert!(matches!(result, Err(AppError::BackendUnavailable)));
    });
}
