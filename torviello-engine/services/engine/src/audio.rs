// Copyright (c) 2026 Torviello.
//! Audio decoding and CTC decoding for the speech routes: pure functions so
//! they are testable without a model. Containers are bounded before decode.
use crate::error::{AppError, AppResult};

/// Longest accepted clip, after which the request is refused as too large.
pub const MAX_AUDIO_SECONDS: usize = 120;
const MAX_CHANNELS: u16 = 8;

/// Mono samples in `[-1, 1]` and the rate they were recorded at.
#[derive(Debug, Clone, PartialEq)]
pub struct Pcm {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
}

impl Pcm {
    #[must_use]
    pub fn duration_ms(&self) -> u64 {
        if self.sample_rate == 0 {
            return 0;
        }
        (self.samples.len() as u64).saturating_mul(1_000) / u64::from(self.sample_rate)
    }
}

fn le_u16(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn le_u32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// Parse a RIFF/WAVE file holding PCM 8/16/24/32-bit integer or 32-bit float
/// samples, downmixing to mono. A non-WAV payload is an unsupported media
/// type; a damaged WAV is invalid input.
pub fn parse_wav(bytes: &[u8]) -> AppResult<Pcm> {
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(AppError::UnsupportedMediaType);
    }
    let mut format: Option<(u16, u16, u32, u16)> = None;
    let mut data: Option<&[u8]> = None;
    let mut offset = 12;
    while offset + 8 <= bytes.len() {
        let id = &bytes[offset..offset + 4];
        let size = le_u32(bytes, offset + 4).ok_or(AppError::InvalidInput)? as usize;
        let body_start = offset + 8;
        let body_end = body_start
            .checked_add(size)
            .ok_or(AppError::InvalidInput)?
            .min(bytes.len());
        match id {
            b"fmt " => {
                let body = &bytes[body_start..body_end];
                format = Some((
                    le_u16(body, 0).ok_or(AppError::InvalidInput)?,
                    le_u16(body, 2).ok_or(AppError::InvalidInput)?,
                    le_u32(body, 4).ok_or(AppError::InvalidInput)?,
                    le_u16(body, 14).ok_or(AppError::InvalidInput)?,
                ));
            }
            b"data" => {
                data = Some(&bytes[body_start..body_end]);
                break;
            }
            _ => {}
        }
        offset = body_start
            .checked_add(size + (size & 1))
            .ok_or(AppError::InvalidInput)?;
    }
    let (tag, channels, sample_rate, bits) = format.ok_or(AppError::InvalidInput)?;
    let data = data.ok_or(AppError::InvalidInput)?;
    if channels == 0 || channels > MAX_CHANNELS || sample_rate == 0 {
        return Err(AppError::InvalidInput);
    }
    let width = usize::from(bits / 8);
    let frame = width * usize::from(channels);
    let supported = matches!((tag, bits), (1, 8 | 16 | 24 | 32) | (3, 32));
    if !supported || frame == 0 {
        return Err(AppError::UnsupportedMediaType);
    }
    let frames = data.len() / frame;
    if frames == 0 {
        return Err(AppError::InvalidInput);
    }
    if frames > MAX_AUDIO_SECONDS * sample_rate as usize {
        return Err(AppError::PayloadTooLarge);
    }
    let samples = if (tag, bits, channels) == (1, 16, 1) {
        // The common case, decoded without the per-sample format dispatch.
        // Bit-identical: a one-element sum is the element, and dividing by
        // one channel is exact.
        data.as_chunks::<2>()
            .0
            .iter()
            .map(|sample| f32::from(i16::from_le_bytes([sample[0], sample[1]])) / 32_768.0)
            .collect::<Vec<f32>>()
    } else {
        data.chunks_exact(frame)
            .map(|chunk| {
                let total: f32 = chunk
                    .chunks_exact(width)
                    .map(|sample| decode_sample(tag, bits, sample))
                    .sum();
                total / f32::from(channels)
            })
            .collect::<Vec<f32>>()
    };
    // Integer samples divided by a power of two are always finite; only float
    // input can carry NaN or infinity.
    if tag == 3 && !crate::runtime::output::all_finite(&samples) {
        return Err(AppError::InvalidInput);
    }
    Ok(Pcm {
        samples,
        sample_rate,
    })
}

#[allow(clippy::cast_precision_loss)]
fn decode_sample(tag: u16, bits: u16, sample: &[u8]) -> f32 {
    match (tag, bits) {
        (1, 8) => (f32::from(sample[0]) - 128.0) / 128.0,
        (1, 16) => f32::from(i16::from_le_bytes([sample[0], sample[1]])) / 32_768.0,
        (1, 24) => {
            let raw = i32::from_le_bytes([0, sample[0], sample[1], sample[2]]) >> 8;
            raw as f32 / 8_388_608.0
        }
        (1, _) => {
            i32::from_le_bytes([sample[0], sample[1], sample[2], sample[3]]) as f32
                / 2_147_483_648.0
        }
        _ => f32::from_le_bytes([sample[0], sample[1], sample[2], sample[3]]),
    }
}

/// Linear-interpolation resampling. When the rates already match (or there
/// is nothing to resample) the samples are handed back without a copy.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
pub fn resample(samples: Vec<f32>, from: u32, to: u32) -> Vec<f32> {
    if from == to || samples.is_empty() || from == 0 || to == 0 {
        return samples;
    }
    let ratio = f64::from(from) / f64::from(to);
    let length = ((samples.len() as f64) / ratio).round().max(1.0) as usize;
    (0..length)
        .map(|index| {
            let position = index as f64 * ratio;
            let left = (position.floor() as usize).min(samples.len() - 1);
            let right = (left + 1).min(samples.len() - 1);
            let fraction = (position - left as f64) as f32;
            samples[left] * (1.0 - fraction) + samples[right] * fraction
        })
        .collect()
}

/// Little-endian signed 16-bit PCM from `[-1, 1]` samples, clamped.
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn to_pcm16(samples: &[f32]) -> Vec<u8> {
    // Sized once and written in place: `flat_map(...).collect()` pushes one
    // byte at a time with a capacity check, as the iterator gives no exact size.
    let mut out = vec![0_u8; samples.len() * 2];
    for (bytes, value) in out.as_chunks_mut::<2>().0.iter_mut().zip(samples) {
        let clamped = if value.is_finite() {
            value.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        bytes.copy_from_slice(&((clamped * 32_767.0).round() as i16).to_le_bytes());
    }
    out
}

/// Wrap mono 16-bit PCM bytes in a canonical 44-byte WAV header.
#[must_use]
pub fn wav_from_pcm16(pcm: &[u8], sample_rate: u32) -> Vec<u8> {
    let length = u32::try_from(pcm.len()).unwrap_or(u32::MAX - 36);
    let mut out = Vec::with_capacity(pcm.len() + 44);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + length).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2_u16.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&length.to_le_bytes());
    out.extend_from_slice(pcm);
    out
}

/// Greedy CTC decode of `[frames, vocab]` logits. The blank is the `<pad>`
/// label (or index 0); `|` separates words; other `<...>` labels are dropped.
#[must_use]
pub fn ctc_greedy(logits: &[f32], vocab: usize, labels: &[String]) -> String {
    if vocab == 0 || labels.len() != vocab {
        return String::new();
    }
    let blank = labels
        .iter()
        .position(|label| label == "<pad>")
        .unwrap_or(0);
    let mut text = String::new();
    let mut previous: Option<usize> = None;
    for frame in logits.chunks_exact(vocab) {
        let best = frame
            .iter()
            .enumerate()
            .fold((0, f32::NEG_INFINITY), |top, (index, value)| {
                if *value > top.1 { (index, *value) } else { top }
            })
            .0;
        if previous != Some(best) && best != blank {
            match labels[best].as_str() {
                "|" => text.push(' '),
                label if label.starts_with('<') && label.ends_with('>') => {}
                label => text.push_str(label),
            }
        }
        previous = Some(best);
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
mod tests {
    use super::*;

    #[test]
    fn a_zero_sample_rate_has_zero_duration() {
        let pcm = Pcm {
            samples: vec![0.0; 100],
            sample_rate: 0,
        };
        assert_eq!(pcm.duration_ms(), 0);
        let one_second = Pcm {
            samples: vec![0.0; 8_000],
            sample_rate: 8_000,
        };
        assert_eq!(one_second.duration_ms(), 1_000);
    }

    fn wav(tag: u16, channels: u16, rate: u32, bits: u16, data: &[u8]) -> Vec<u8> {
        let frame = u32::from(channels) * u32::from(bits / 8);
        let mut out = b"RIFF".to_vec();
        out.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16_u32.to_le_bytes());
        out.extend_from_slice(&tag.to_le_bytes());
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * frame).to_le_bytes());
        out.extend_from_slice(&(frame as u16).to_le_bytes());
        out.extend_from_slice(&bits.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(data);
        out
    }

    fn pcm16(values: &[i16]) -> Vec<u8> {
        values
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect()
    }

    #[test]
    fn pcm16_mono_decodes_to_unit_range_and_reports_duration() {
        let pcm = parse_wav(&wav(
            1,
            1,
            16_000,
            16,
            &pcm16(&[0, 16_384, -32_768, 32_767]),
        ))
        .expect("wav");
        assert_eq!(pcm.sample_rate, 16_000);
        assert!((pcm.samples[1] - 0.5).abs() < 1e-6);
        assert!((pcm.samples[2] + 1.0).abs() < 1e-6);
        let one_second = parse_wav(&wav(1, 1, 8_000, 16, &pcm16(&[0; 8_000]))).expect("wav");
        assert_eq!(one_second.duration_ms(), 1_000);
    }

    #[test]
    fn stereo_is_downmixed_and_other_sample_formats_decode() {
        let stereo = parse_wav(&wav(
            1,
            2,
            16_000,
            16,
            &pcm16(&[16_384, -16_384, 8_192, 8_192]),
        ))
        .expect("wav");
        assert_eq!(stereo.samples.len(), 2);
        assert!(stereo.samples[0].abs() < 1e-6);
        assert!((stereo.samples[1] - 0.25).abs() < 1e-6);
        let eight = parse_wav(&wav(1, 1, 8_000, 8, &[128, 255])).expect("wav");
        assert!(eight.samples[0].abs() < 1e-6 && eight.samples[1] > 0.99);
        let float = parse_wav(&wav(3, 1, 16_000, 32, &0.25_f32.to_le_bytes())).expect("wav");
        assert!((float.samples[0] - 0.25).abs() < 1e-6);
        let wide = parse_wav(&wav(1, 1, 16_000, 24, &[0, 0, 0x40])).expect("wav");
        assert!((wide.samples[0] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn non_wav_damaged_empty_and_oversized_payloads_are_rejected() {
        assert!(matches!(
            parse_wav(b"ID3 not a wav"),
            Err(AppError::UnsupportedMediaType)
        ));
        assert!(matches!(
            parse_wav(b""),
            Err(AppError::UnsupportedMediaType)
        ));
        assert!(matches!(
            parse_wav(&wav(1, 1, 16_000, 16, &[])),
            Err(AppError::InvalidInput)
        ));
        assert!(matches!(
            parse_wav(&wav(1, 0, 16_000, 16, &[0, 0])),
            Err(AppError::InvalidInput)
        ));
        assert!(matches!(
            parse_wav(&wav(2, 1, 16_000, 16, &[0, 0])),
            Err(AppError::UnsupportedMediaType)
        ));
        let mut no_data = wav(1, 1, 16_000, 16, &[0, 0]);
        no_data.truncate(36);
        assert!(matches!(parse_wav(&no_data), Err(AppError::InvalidInput)));
        let too_long = wav(1, 1, 8_000, 8, &vec![128; MAX_AUDIO_SECONDS * 8_000 + 1]);
        assert!(matches!(
            parse_wav(&too_long),
            Err(AppError::PayloadTooLarge)
        ));
    }

    #[test]
    fn resampling_preserves_duration_and_endpoints() {
        let ramp: Vec<f32> = (0..8).map(|value| value as f32).collect();
        assert_eq!(resample(ramp.clone(), 8_000, 8_000), ramp);
        let up = resample(ramp.clone(), 8_000, 16_000);
        assert_eq!(up.len(), 16);
        assert!((up[0]).abs() < 1e-6 && (up[1] - 0.5).abs() < 1e-6);
        let down = resample(ramp.clone(), 16_000, 8_000);
        assert_eq!(down.len(), 4);
        assert!((down[1] - 2.0).abs() < 1e-6);
        assert_eq!(resample(Vec::new(), 8_000, 16_000), [] as [f32; 0]);
    }

    #[test]
    fn pcm16_encoding_clamps_and_round_trips_through_the_wav_parser() {
        let pcm = to_pcm16(&[0.0, 0.5, -1.0, 2.0, f32::NAN]);
        assert_eq!(pcm.len(), 10);
        assert_eq!(i16::from_le_bytes([pcm[2], pcm[3]]), 16_384);
        assert_eq!(i16::from_le_bytes([pcm[4], pcm[5]]), -32_767);
        assert_eq!(
            i16::from_le_bytes([pcm[6], pcm[7]]),
            32_767,
            "values above range clamp"
        );
        assert_eq!(
            i16::from_le_bytes([pcm[8], pcm[9]]),
            0,
            "non-finite becomes silence"
        );
        let wav = wav_from_pcm16(&pcm, 24_000);
        assert_eq!(wav.len(), 44 + pcm.len());
        let parsed = parse_wav(&wav).expect("our own wav parses");
        assert_eq!(parsed.sample_rate, 24_000);
        assert_eq!(parsed.samples.len(), 5);
        assert!((parsed.samples[1] - 0.5).abs() < 1e-3);
    }

    fn labels() -> Vec<String> {
        ["<pad>", "<s>", "</s>", "<unk>", "|", "h", "i", "y", "o"]
            .iter()
            .map(|label| (*label).to_owned())
            .collect()
    }

    fn one_hot(ids: &[usize], vocab: usize) -> Vec<f32> {
        ids.iter()
            .flat_map(|id| (0..vocab).map(move |index| if index == *id { 1.0 } else { 0.0 }))
            .collect()
    }

    #[test]
    fn ctc_collapses_repeats_drops_blanks_and_special_tokens_and_spaces_words() {
        let vocab = labels().len();
        let frames = one_hot(&[5, 5, 0, 6, 0, 4, 7, 8, 3, 1], vocab);
        assert_eq!(ctc_greedy(&frames, vocab, &labels()), "hi yo");
        let double = one_hot(&[5, 0, 5], vocab);
        assert_eq!(
            ctc_greedy(&double, vocab, &labels()),
            "hh",
            "a blank separates real repeats"
        );
        let padded = one_hot(&[4, 4, 5, 4, 4, 6, 4], vocab);
        assert_eq!(ctc_greedy(&padded, vocab, &labels()), "h i");
        assert_eq!(ctc_greedy(&[], vocab, &labels()), "");
        assert_eq!(
            ctc_greedy(&frames, vocab + 1, &labels()),
            "",
            "vocab mismatch decodes nothing"
        );
    }
}
