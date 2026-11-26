// Copyright (c) 2026 Torviello.
//! T-AUD-*: the audio paths (ticket 0060, Task 6; H4, H5). WAV decode,
//! resampling, and PCM encoding are compared bit for bit with the original
//! code, kept verbatim in `support/reference_audio.rs`.
#[path = "../support/reference_audio.rs"]
mod reference_audio;

use allocation_counter::measure;
use torviello_engine::audio::{parse_wav, resample, to_pcm16};

/// Deterministic xorshift bytes.
fn noise(seed: u64, count: usize) -> Vec<u8> {
    let mut state = seed | 1;
    (0..count)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 56) as u8
        })
        .collect()
}

fn wav(tag: u16, channels: u16, rate: u32, bits: u16, data: &[u8]) -> Vec<u8> {
    let frame = channels * (bits / 8);
    let size = u32::try_from(data.len()).expect("size");
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&(36 + size).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&tag.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * u32::from(frame)).to_le_bytes());
    out.extend_from_slice(&frame.to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(data);
    out
}

/// Every supported format and channel count, odd lengths, a trailing partial
/// frame, float NaN/infinity, an extra chunk, and refused containers.
fn corpus() -> Vec<Vec<u8>> {
    let mut files = Vec::new();
    let mut seed = 1;
    for (tag, bits) in [(1, 8), (1, 16), (1, 24), (1, 32), (3, 32)] {
        for channels in [1, 2, 3, 8] {
            for frames in [1, 7, 1_000] {
                seed += 1;
                let width = usize::from(bits / 8) * usize::from(channels);
                let mut data = noise(seed, frames * width + 1);
                if tag == 3 {
                    // Keep floats mostly finite and in range: random bytes
                    // would be NaN or huge far too often.
                    for sample in data.chunks_exact_mut(4) {
                        let value = (f32::from(sample[0]) - 128.0) / 128.0;
                        sample.copy_from_slice(&value.to_le_bytes());
                    }
                }
                files.push(wav(tag, channels, 16_000, bits, &data));
            }
        }
    }
    for special in [f32::NAN, f32::INFINITY, -0.0, 3.5] {
        files.push(wav(3, 1, 8_000, 32, &special.to_le_bytes()));
    }
    let mut extra = wav(1, 1, 8_000, 16, &noise(9, 64));
    extra.splice(12..12, *b"LIST\x03\x00\x00\x00abc\x00");
    files.push(extra);
    files.push(wav(1, 1, 8_000, 12, &[0; 6]));
    files.push(wav(1, 1, 1, 16, &noise(3, 2 * 121)));
    files.push(b"RIFF\x00\x00\x00\x00WAVE".to_vec());
    files
}

fn bits(values: &[f32]) -> Vec<u32> {
    values.iter().map(|value| value.to_bits()).collect()
}

/// T-AUD-1 (H4): every WAV decodes to the same samples (bit for bit) and rate,
/// or is refused with the same error, as the original.
#[test]
fn t_aud_1_wav_decoding_is_identical_to_the_original() {
    for file in corpus() {
        match (parse_wav(&file), reference_audio::parse_wav(&file)) {
            (Ok(actual), Ok(expected)) => {
                assert_eq!(actual.sample_rate, expected.sample_rate);
                assert_eq!(bits(&actual.samples), bits(&expected.samples));
            }
            (Err(actual), Err(expected)) => {
                assert_eq!(format!("{actual:?}"), format!("{expected:?}"));
            }
            (actual, expected) => panic!("{actual:?} vs {expected:?}"),
        }
    }
}

/// T-AUD-2 (H4): resampling is identical for up, down, equal, and extreme ratios.
#[test]
fn t_aud_2_resampling_is_identical_to_the_original() {
    let samples: Vec<f32> = noise(77, 4_001)
        .iter()
        .map(|byte| (f32::from(*byte) - 128.0) / 128.0)
        .collect();
    for (from, to) in [
        (8_000, 16_000),
        (44_100, 16_000),
        (16_000, 24_000),
        (48_000, 8_000),
        (16_000, 16_000),
        (1, 16_000),
        (16_000, 1),
        (0, 16_000),
        (16_000, 0),
    ] {
        for input in [&samples[..], &samples[..1], &[][..]] {
            let expected = reference_audio::resample(input, from, to);
            let actual = resample(input.to_vec(), from, to);
            assert_eq!(
                bits(&actual),
                bits(&expected),
                "{from} -> {to}, {}",
                input.len()
            );
        }
    }
}

/// T-AUD-3 (H4): 16-bit encoding is identical, including clamping and non-finite.
#[test]
fn t_aud_3_pcm16_encoding_is_identical_to_the_original() {
    let mut samples = vec![
        0.0,
        -0.0,
        0.5,
        -1.0,
        1.0,
        2.0,
        -3.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1e-9,
        0.999_99,
    ];
    samples.extend(
        noise(5, 3_001)
            .iter()
            .map(|byte| (f32::from(*byte) - 128.0) / 100.0),
    );
    assert_eq!(to_pcm16(&samples), reference_audio::to_pcm16(&samples));
    assert!(to_pcm16(&[]).is_empty());
}

/// T-AUD-4 (H5): resampling at an equal rate hands the samples back without a
/// copy, decoding 16-bit mono allocates no more than the original, and
/// encoding stays one exact-size allocation (it already was: `flat_map` over
/// two-byte arrays reports an exact size, so the planned capacity rewrite was
/// measured as no gain and not made).
#[test]
fn t_aud_4_the_audio_paths_allocate_less() {
    let samples: Vec<f32> = (0..24_000_u16)
        .map(|index| f32::from(index % 200) / 200.0)
        .collect();
    let encoded = measure(|| {
        std::hint::black_box(to_pcm16(&samples));
    });
    let original_encoded = measure(|| {
        std::hint::black_box(reference_audio::to_pcm16(&samples));
    });
    assert_eq!(encoded.count_total, 1, "one exact-size allocation");
    assert_eq!(encoded.bytes_total, 2 * samples.len() as u64);
    assert_eq!(original_encoded.bytes_total, encoded.bytes_total);

    let owned = samples.clone();
    let pointer = owned.as_ptr();
    let mut same = Vec::new();
    let identity = measure(|| same = resample(owned, 16_000, 16_000));
    assert_eq!(identity.count_total, 0, "an equal rate must not copy");
    assert_eq!(same.as_ptr(), pointer, "the same buffer comes back");
    let original_identity = measure(|| {
        std::hint::black_box(reference_audio::resample(&samples, 16_000, 16_000));
    });
    assert_eq!(original_identity.count_total, 1);

    let file = wav(1, 1, 16_000, 16, &noise(11, 2 * 16_000));
    let decoded = measure(|| {
        std::hint::black_box(parse_wav(&file).expect("wav"));
    });
    let original_decoded = measure(|| {
        std::hint::black_box(reference_audio::parse_wav(&file).expect("wav"));
    });
    eprintln!(
        "to_pcm16 {} vs {}, resample(equal) {} vs {}, parse_wav {} vs {} allocations",
        encoded.count_total,
        original_encoded.count_total,
        identity.count_total,
        original_identity.count_total,
        decoded.count_total,
        original_decoded.count_total
    );
    assert!(decoded.count_total <= original_decoded.count_total);
}
