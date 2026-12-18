// Copyright (c) 2026 Torviello.
//! The ORIGINAL audio decode, resample, and PCM encode, kept verbatim (ticket
//! 0060, Task 6) as the reference for differential and allocation tests. The
//! engine no longer uses this copy; do not edit it.
#![allow(dead_code, clippy::all, clippy::pedantic)]

use torviello_engine::AppError;
use torviello_engine::audio::{MAX_AUDIO_SECONDS, Pcm};

type AppResult<T> = Result<T, AppError>;
const MAX_CHANNELS: u16 = 8;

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
    let samples = data
        .chunks_exact(frame)
        .map(|chunk| {
            let total: f32 = chunk
                .chunks_exact(width)
                .map(|sample| decode_sample(tag, bits, sample))
                .sum();
            total / f32::from(channels)
        })
        .collect::<Vec<f32>>();
    if samples.iter().any(|value| !value.is_finite()) {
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

/// Linear-interpolation resampling; identity when the rates already match.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
pub fn resample(samples: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || samples.is_empty() || from == 0 || to == 0 {
        return samples.to_vec();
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
    samples
        .iter()
        .flat_map(|value| {
            let clamped = if value.is_finite() {
                value.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            ((clamped * 32_767.0).round() as i16).to_le_bytes()
        })
        .collect()
}
