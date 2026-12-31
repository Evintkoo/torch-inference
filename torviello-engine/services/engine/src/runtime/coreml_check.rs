// Copyright (c) 2026 Torviello.
//! What `CoreML` compiled is never taken on trust: before a model is first served
//! by it, a few fixed pictures go through it and through the processor, and the
//! answers have to agree. A graph can be compiled wrongly without any error.
use std::path::Path;

use ort::environment::Environment;
use ort::session::Session;
use ort::value::TensorRef;

use super::ImageSpec;

/// The largest difference that still counts as the same answer, measured
/// against the spread of the processor's scores. On the catalog's classifiers
/// fp16 gave at most 0.02 and the fault of 1.3.0 at least 0.8.
pub(super) const LIMIT: f32 = 0.1;

/// How far `session` is from the processor, the worst over every picture and
/// class. `None` when the two could not be compared.
pub(super) fn difference(
    environment: &Environment,
    asset: &Path,
    session: &mut Session,
    image: ImageSpec,
) -> Option<f32> {
    let mut reference = Session::builder(environment)
        .ok()?
        .commit_from_file(asset)
        .ok()?;
    let mut worst = 0.0_f32;
    for picture in pictures(image) {
        let expected = answer(&mut reference, image, &picture)?;
        if !expected.iter().all(|value| value.is_finite()) {
            return None;
        }
        let got = answer(session, image, &picture)?;
        worst = worst.max(distance(&expected, &got));
    }
    Some(worst)
}

fn answer(session: &mut Session, image: ImageSpec, picture: &[f32]) -> Option<Vec<f32>> {
    let shape = [
        1,
        i64::from(image.channels),
        i64::from(image.height),
        i64::from(image.width),
    ];
    let name = session.inputs().first()?.name().to_owned();
    let tensor = TensorRef::from_array_view((shape.to_vec(), picture)).ok()?;
    let outputs = session.run(ort::inputs![name.as_str() => tensor]).ok()?;
    let (_, values) = outputs[0].try_extract_tensor::<f32>().ok()?;
    Some(values.to_vec())
}

/// Infinite for answers of another length or with a value that is not a number.
fn distance(expected: &[f32], got: &[f32]) -> f32 {
    if expected.len() != got.len() || !got.iter().all(|value| value.is_finite()) {
        return f32::INFINITY;
    }
    let (low, high) = expected
        .iter()
        .fold((f32::MAX, f32::MIN), |(low, high), &value| {
            (low.min(value), high.max(value))
        });
    // A flat answer has no spread to measure against.
    let scale = (high - low).max(0.05 * high.abs().max(low.abs())).max(1e-3);
    expected
        .iter()
        .zip(got)
        .map(|(a, b)| (a - b).abs() / scale)
        .fold(0.0, f32::max)
}

/// Noise, ramps and blocks, channel after channel, each value from -2 to 2 as a
/// normalized photo has them. None is flat: pooling one pixel, as 1.3.0 did,
/// gives a flat picture's right answer.
#[allow(clippy::cast_precision_loss)]
fn pictures(image: ImageSpec) -> [Vec<f32>; 3] {
    let (channels, height, width) = (
        image.channels as usize,
        image.height as usize,
        image.width as usize,
    );
    let each = |value: &mut dyn FnMut(usize, usize, usize) -> f32| {
        let mut out = Vec::with_capacity(channels * height * width);
        for c in 0..channels {
            for y in 0..height {
                out.extend((0..width).map(|x| value(c, y, x)));
            }
        }
        out
    };
    let mut state = 0x2545_f491_u32;
    let noise = each(&mut |_, _, _| {
        // A linear congruential step; its upper bits are the random ones.
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f32::from(u16::try_from(state >> 16).unwrap_or(0)) / 16_384.0 - 2.0
    });
    let ramps = each(&mut |c, y, x| {
        let (across, down) = (x as f32 / width as f32, y as f32 / height as f32);
        match c % 3 {
            0 => 4.0 * across - 2.0,
            1 => 4.0 * down - 2.0,
            _ => 2.0 - 2.0 * (across + down),
        }
    });
    let blocks = each(&mut |c, y, x| {
        // The first block is dark, most of the picture is not.
        if (x / (width / 4 + c).max(1) + y / (height / 3 + c).max(1)) % 3 == 0 {
            -1.8
        } else {
            1.7
        }
    });
    [noise, ramps, blocks]
}

#[cfg(test)]
mod tests {
    use super::{ImageSpec, LIMIT, distance, pictures};

    /// A flat picture, or one that starts at its mean, would give the right
    /// answer with one pixel pooled instead of all.
    #[test]
    fn no_picture_has_its_mean_in_the_first_pixel() {
        let image = ImageSpec {
            channels: 3,
            height: 224,
            width: 224,
        };
        for (number, picture) in pictures(image).iter().enumerate() {
            let channel = &picture[..224 * 224];
            let mean = channel.iter().sum::<f32>() / 50_176.0;
            assert!(
                (channel[0] - mean).abs() > 0.5,
                "picture {number}: {} against {mean}",
                channel[0]
            );
        }
    }

    #[test]
    fn the_distance_is_measured_against_the_spread_of_the_scores() {
        let expected = [-2.0, 0.0, 8.0];
        assert!(distance(&expected, &[-2.0, 0.1, 8.0]) < LIMIT);
        assert!(distance(&expected, &[-2.0, 2.0, 8.0]) > LIMIT);
        assert!(distance(&[0.5; 3], &[0.5005; 3]) < LIMIT);
        for wrong in [&[-2.0, 0.0][..], &[-2.0, 0.0, f32::NAN]] {
            assert!(distance(&expected, wrong).is_infinite());
        }
    }
}
