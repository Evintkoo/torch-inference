// Copyright (c) 2026 Torviello.
//! What `CoreML` compiled is never taken on trust: before a model is first served
//! by it, a few fixed pictures go through it and through the processor, and the
//! answers have to agree. A graph can be compiled wrongly without any error.
use std::path::Path;

use ort::environment::Environment;
use ort::session::Session;
use ort::value::TensorRef;

use super::ImageSpec;
use crate::runtime::output::softmax_in_place;

/// The largest difference of one score, from 0 to 1, that still counts as the
/// same answer. On the catalog's classifiers and cuts of them to two and ten
/// classes fp16 gave at most 0.04; pooling one pixel, as 1.3.0 did, or swapped
/// channels gave at least 0.4.
pub(super) const LIMIT: f32 = 0.1;

/// How far a session is from the processor, the worst over the pictures.
pub(super) struct Difference {
    /// Of one score, as a person gets it: this alone decides.
    pub(super) score: f32,
    /// Of one raw output, against the spread of the processor's. For the log: a
    /// head with few classes has too little spread to judge by.
    pub(super) logit: f32,
}

impl Difference {
    pub(super) fn agrees(&self) -> bool {
        self.score <= LIMIT
    }
}

/// `None` when the two could not be compared.
pub(super) fn difference(
    environment: &Environment,
    asset: &Path,
    session: &mut Session,
    image: ImageSpec,
) -> Option<Difference> {
    let mut reference = Session::builder(environment)
        .ok()?
        .commit_from_file(asset)
        .ok()?;
    let mut worst = Difference {
        score: 0.0,
        logit: 0.0,
    };
    for picture in pictures(image) {
        let expected = answer(&mut reference, image, &picture)?;
        if !expected.iter().all(|value| value.is_finite()) {
            return None;
        }
        let got = answer(session, image, &picture)?;
        worst.score = worst.score.max(score_distance(&expected, &got));
        worst.logit = worst.logit.max(logit_distance(&expected, &got));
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

/// The largest difference of one score. A model that answers in probabilities is
/// compared by them; any other by the softmax of its outputs, as the engine
/// answers. Infinite for another length or a value that is not a number.
fn score_distance(expected: &[f32], got: &[f32]) -> f32 {
    if expected.len() != got.len() || !got.iter().all(|value| value.is_finite()) {
        return f32::INFINITY;
    }
    let (mut ours, mut theirs) = (expected.to_vec(), got.to_vec());
    let probabilities = expected.iter().all(|value| (0.0..=1.0).contains(value))
        && (expected.iter().sum::<f32>() - 1.0).abs() < 1e-3;
    if !probabilities {
        softmax_in_place(&mut ours);
        softmax_in_place(&mut theirs);
    }
    ours.iter()
        .zip(&theirs)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max)
}

fn logit_distance(expected: &[f32], got: &[f32]) -> f32 {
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

/// Colours as a normalized photo has them.
const RED: [f32; 3] = [2.2, -1.8, -1.6];
const WHITE: [f32; 3] = [2.2, 2.4, 2.6];
const GREEN: [f32; 3] = [-1.8, 2.2, -1.4];
const BROWN: [f32; 3] = [0.3, -0.8, -1.2];

/// Rings, stripes and dots in two colours each. The catalog's classifiers answer
/// them with confidence, so a wrong graph shows in the scores; a flat picture, or
/// one with its mean in every pixel, would give the right answer with one pixel
/// pooled instead of all.
#[allow(clippy::cast_precision_loss)]
fn pictures(image: ImageSpec) -> [Vec<f32>; 3] {
    let (channels, height, width) = (
        image.channels as usize,
        image.height as usize,
        image.width as usize,
    );
    let two = |first: [f32; 3], second: [f32; 3], mask: &dyn Fn(usize, usize) -> bool| {
        let mut out = Vec::with_capacity(channels * height * width);
        for c in 0..channels {
            for y in 0..height {
                out.extend((0..width).map(|x| {
                    if mask(y, x) {
                        first[c % 3]
                    } else {
                        second[c % 3]
                    }
                }));
            }
        }
        out
    };
    let ring = (width / 16).max(1) as f32;
    let rings = two(GREEN, BROWN, &|y, x| {
        let down = y as f32 - height as f32 / 2.0;
        let across = x as f32 - width as f32 / 2.0;
        (down.hypot(across) / ring).floor() % 2.0 < 0.5
    });
    let stripe = (height / 28).max(1);
    let stripes = two(RED, WHITE, &|y, _| (y / stripe) % 2 == 0);
    let radius = (width / 56).max(1);
    let dots = two(RED, WHITE, &|y, x| {
        let from_centre = |v: usize| (v % (3 * radius)) as f32 - 1.5 * radius as f32;
        from_centre(x).hypot(from_centre(y)) < radius as f32
    });
    [rings, stripes, dots]
}

#[cfg(test)]
mod tests {
    use super::{Difference, ImageSpec, LIMIT, pictures, score_distance};

    /// A flat picture, or one that starts at its mean in every channel, would give the right
    /// answer with one pixel pooled instead of all.
    #[test]
    fn no_picture_has_its_mean_in_the_first_pixel() {
        let image = ImageSpec {
            channels: 3,
            height: 224,
            width: 224,
        };
        for (number, picture) in pictures(image).iter().enumerate() {
            let apart = picture.chunks(50_176).any(|channel| {
                let mean = channel.iter().sum::<f32>() / 50_176.0;
                (channel[0] - mean).abs() > 0.5
            });
            assert!(apart, "picture {number}");
        }
    }

    #[test]
    fn the_logits_alone_refuse_nothing() {
        let judged = |score, logit| Difference { score, logit }.agrees();
        assert!(judged(0.01, 0.9));
        assert!(!judged(0.5, 0.0));
    }

    /// A two-class head has no spread to speak of: its logits, 0.2 apart, may
    /// be 0.06 off each and the person gets the same scores.
    #[test]
    fn the_answers_are_judged_by_the_scores_a_person_gets() {
        assert!(score_distance(&[3.0, 3.2], &[3.06, 3.13]) < LIMIT);
        // Offset logits mean the same scores.
        assert!(score_distance(&[1.0, 2.0, 3.0], &[301.0, 302.0, 303.0]) < 1e-3);
        assert!(score_distance(&[-2.0, 0.0, 8.0], &[8.0, 0.0, -2.0]) > 0.9);
        // A model that answers in probabilities is taken at its word.
        assert!(score_distance(&[0.9, 0.1], &[0.75, 0.25]) > LIMIT);
        assert!(score_distance(&[0.9, 0.1], &[0.899, 0.101]) < LIMIT);
        for wrong in [&[-2.0, 0.0][..], &[-2.0, 0.0, f32::NAN]] {
            assert!(score_distance(&[-2.0, 0.0, 8.0], wrong).is_infinite());
        }
    }
}
