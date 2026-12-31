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
/// same answer. On the catalog's classifiers and cuts of them fp16 gave at most
/// 0.04; pooling one pixel, as 1.3.0 did, or swapped channels gave at least 0.4.
pub(super) const LIMIT: f32 = 0.1;
/// For a model that answers in probabilities: below this top score on every
/// picture the scores may hardly move whatever the graph does, and their logs
/// decide as well. Raw outputs are compared whatever the scores.
///
/// Still hidden: a fault in a head whose confident answers to the pictures do
/// not change (two classes; probabilities, of any number), and with more
/// classes, rarely, swapped channels.
const FLAT: f32 = 0.5;
/// The largest difference of one output, against the spread of the processor's
/// outputs over all pictures. Healthy classifiers and cuts of them to three or
/// more classes gave at most 0.02; the two faults at least 0.19.
const OUTPUT_LIMIT: f32 = 0.08;

/// How far a session is from the processor, the worst over the pictures.
pub(super) struct Difference {
    /// Of one score, as a person gets it.
    pub(super) score: f32,
    /// Of one output (the log of a probability), each answer taken from its own
    /// mean.
    pub(super) logit: f32,
    /// The processor's highest score on any picture.
    pub(super) top: f32,
    probabilities: bool,
    classes: usize,
}

impl Difference {
    pub(super) fn agrees(&self) -> bool {
        self.score <= LIMIT && !(self.outputs_decide() && self.logit > OUTPUT_LIMIT)
    }

    /// With two classes the outputs have too little spread to judge by.
    fn outputs_decide(&self) -> bool {
        self.classes > 2 && (!self.probabilities || self.top < FLAT)
    }
}

/// `None` when nothing can be told: answers that are not numbers, or outputs that
/// should decide and do not move at all.
fn judge(expected: &[Vec<f32>; 3], got: &[Vec<f32>; 3]) -> Option<Difference> {
    let mut worst = Difference {
        score: 0.0,
        logit: 0.0,
        top: 0.0,
        probabilities: true,
        classes: expected[0].len(),
    };
    let (mut low, mut high, mut apart) = (f32::MAX, f32::MIN, 0.0_f32);
    for (expected, got) in expected.iter().zip(got) {
        if !expected.iter().all(|value| value.is_finite()) {
            return None;
        }
        worst.score = worst.score.max(score_distance(expected, got));
        let probabilities = are_probabilities(expected);
        worst.probabilities &= probabilities;
        let top = scores(expected, probabilities)
            .into_iter()
            .fold(0.0, f32::max);
        worst.top = worst.top.max(top);
        let (ours, theirs) = (
            centred(expected, probabilities),
            centred(got, probabilities),
        );
        if ours.len() != theirs.len() || theirs.iter().any(|value| !value.is_finite()) {
            apart = f32::INFINITY;
        }
        for (a, b) in ours.iter().zip(&theirs) {
            (low, high) = (low.min(*a), high.max(*a));
            apart = apart.max((a - b).abs());
        }
    }
    let spread = high - low;
    let moves = spread > 1e-5;
    if !moves && worst.outputs_decide() && worst.score <= LIMIT {
        return None;
    }
    worst.logit = apart / spread.max(1e-5);
    Some(worst)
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
    let mut expected: [Vec<f32>; 3] = Default::default();
    let mut got: [Vec<f32>; 3] = Default::default();
    for (number, picture) in pictures(image).iter().enumerate() {
        expected[number] = answer(&mut reference, image, picture)?;
        got[number] = answer(session, image, picture)?;
    }
    judge(&expected, &got)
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

fn are_probabilities(values: &[f32]) -> bool {
    values.iter().all(|value| (0.0..=1.0).contains(value))
        && (values.iter().sum::<f32>() - 1.0).abs() < 1e-3
}

/// A model that answers in probabilities is taken at its word; any other output
/// is read by its softmax, as the engine answers.
fn scores(values: &[f32], probabilities: bool) -> Vec<f32> {
    let mut scores = values.to_vec();
    if !probabilities {
        softmax_in_place(&mut scores);
    }
    scores
}

/// The outputs, or the logs of the probabilities, less their mean: what decides
/// which class wins, however small. Below a millionth a probability is noise.
#[allow(clippy::cast_precision_loss)]
fn centred(values: &[f32], probabilities: bool) -> Vec<f32> {
    let mut out: Vec<f32> = values.to_vec();
    if probabilities {
        for value in &mut out {
            *value = value.max(1e-6).ln();
        }
    }
    let mean = out.iter().sum::<f32>() / out.len().max(1) as f32;
    for value in &mut out {
        *value -= mean;
    }
    out
}

/// The largest difference of one score. Infinite for another length or a value
/// that is not a number.
fn score_distance(expected: &[f32], got: &[f32]) -> f32 {
    if expected.len() != got.len() || !got.iter().all(|value| value.is_finite()) {
        return f32::INFINITY;
    }
    let probabilities = are_probabilities(expected);
    scores(expected, probabilities)
        .iter()
        .zip(&scores(got, probabilities))
        .map(|(a, b)| (a - b).abs())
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
    use super::{ImageSpec, LIMIT, judge, pictures, score_distance};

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

    /// Whether three pictures' answers agree; `None` when that cannot be told.
    fn agreed(expected: &[&[f32]; 3], got: &[&[f32]; 3]) -> Option<bool> {
        let owned = |rows: &[&[f32]; 3]| rows.map(<[f32]>::to_vec);
        judge(&owned(expected), &owned(got)).map(|difference| difference.agrees())
    }

    /// A graph with fewer outputs than the reference has nothing to agree with.
    #[test]
    fn answers_of_another_length_do_not_agree() {
        let reference: [&[f32]; 3] = [&[1.0, 2.0, 3.0], &[3.0, 1.0, 2.0], &[2.0, 3.0, 1.0]];
        let shorter: [&[f32]; 3] = [&[1.0, 2.0], &[3.0, 1.0], &[2.0, 3.0]];
        assert_eq!(agreed(&reference, &shorter), Some(false));
    }

    /// Scores that stay near a third whatever the picture cannot show a broken
    /// graph; the outputs behind them can.
    #[test]
    fn flat_scores_are_judged_by_the_outputs_too() {
        let logits: [&[f32]; 3] = [
            &[0.01, 0.02, 0.03],
            &[0.03, 0.01, 0.02],
            &[0.02, 0.03, 0.01],
        ];
        let near: [&[f32]; 3] = [
            &[0.0101, 0.02, 0.03],
            &[0.03, 0.01, 0.02],
            &[0.02, 0.03, 0.01],
        ];
        let broken: [&[f32]; 3] = [&[0.02, 0.02, 0.02]; 3];
        assert_eq!(agreed(&logits, &near), Some(true));
        assert_eq!(agreed(&logits, &broken), Some(false));
        let probabilities: [&[f32]; 3] = [
            &[0.34, 0.33, 0.33],
            &[0.33, 0.34, 0.33],
            &[0.33, 0.33, 0.34],
        ];
        let uniform: [&[f32]; 3] = [&[0.333_333, 0.333_334, 0.333_333]; 3];
        assert_eq!(agreed(&probabilities, &probabilities), Some(true));
        assert_eq!(agreed(&probabilities, &uniform), Some(false));
    }

    /// The log of a probability is the output it came from: a class moved from
    /// a hundredth to a thousandth shows there and nowhere else.
    #[test]
    fn flat_probabilities_are_compared_by_their_logs() {
        let said: [&[f32]; 3] = [&[0.4, 0.3, 0.29, 0.01]; 3];
        let got: [&[f32]; 3] = [&[0.4, 0.3, 0.299, 0.001]; 3];
        assert_eq!(agreed(&said, &got), Some(false));
    }

    /// Raw outputs are compared however sure the head is: a confident answer
    /// can stay the same while the graph behind it is wrong.
    #[test]
    fn raw_outputs_of_three_classes_or_more_always_decide() {
        let sure: [&[f32]; 3] = [&[9.0, 0.0, 0.0], &[0.0, 9.0, 0.0], &[0.0, 0.0, 9.0]];
        let behind: [&[f32]; 3] = [&[9.0, 3.0, 0.0], &[0.0, 9.0, 3.0], &[3.0, 0.0, 9.0]];
        assert_eq!(agreed(&sure, &sure), Some(true));
        assert_eq!(agreed(&sure, &behind), Some(false));
    }

    /// A head with two classes has too little spread, and a confident head that
    /// answers in probabilities is judged by what it says.
    #[test]
    fn two_classes_and_confident_probabilities_are_judged_by_the_scores() {
        let two: [&[f32]; 3] = [&[0.01, 0.02], &[0.02, 0.01], &[0.01, 0.02]];
        let other: [&[f32]; 3] = [&[0.02, 0.01], &[0.01, 0.02], &[0.02, 0.01]];
        assert_eq!(agreed(&two, &other), Some(true));
        let sure: [&[f32]; 3] = [&[0.98, 0.01, 0.01]; 3];
        let behind: [&[f32]; 3] = [&[0.98, 0.019, 0.001]; 3];
        assert_eq!(agreed(&sure, &behind), Some(true));
    }

    /// The same answer to every picture, with nothing to set one class apart,
    /// says nothing about the graph.
    #[test]
    fn a_head_that_says_nothing_cannot_be_judged() {
        let level: [&[f32]; 3] = [&[1.0, 1.0, 1.0]; 3];
        assert_eq!(agreed(&level, &level), None);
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
