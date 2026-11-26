// Copyright (c) 2026 Torviello.
//! The ORIGINAL classify preprocessing, kept verbatim (ticket 0060, Task 4) as
//! the reference for differential tests and the frozen allocation baseline.
//! The engine no longer uses it; do not edit it.
#![allow(dead_code)]

use image::imageops::FilterType;
use torviello_engine::AppError;
use torviello_engine::runtime::ImageSpec;

type AppResult<T> = Result<T, AppError>;

/// Resize to the model input and scale to `[0, 1]`, channel-first.
pub fn normalize(image: &image::DynamicImage, spec: ImageSpec) -> AppResult<Vec<f32>> {
    let mut channels = Vec::with_capacity(spec.channels as usize);
    match spec.channels {
        1 => {
            let resized = image::imageops::resize(
                &image.to_luma8(),
                spec.width,
                spec.height,
                FilterType::Triangle,
            );
            channels.push(resized.pixels().map(|pixel| pixel[0]).collect::<Vec<_>>());
        }
        3 => {
            let resized = image::imageops::resize(
                &image.to_rgb8(),
                spec.width,
                spec.height,
                FilterType::Triangle,
            );
            for channel in 0..3 {
                channels.push(
                    resized
                        .pixels()
                        .map(|pixel| pixel[channel])
                        .collect::<Vec<_>>(),
                );
            }
        }
        4 => {
            let resized = image::imageops::resize(
                &image.to_rgba8(),
                spec.width,
                spec.height,
                FilterType::Triangle,
            );
            for channel in 0..4 {
                channels.push(
                    resized
                        .pixels()
                        .map(|pixel| pixel[channel])
                        .collect::<Vec<_>>(),
                );
            }
        }
        _ => return Err(AppError::BackendUnavailable),
    }

    Ok(channels
        .into_iter()
        .flat_map(|channel| {
            channel
                .into_iter()
                .map(|value| f32::from(value) / 255.0)
                .collect::<Vec<_>>()
        })
        .collect())
}
