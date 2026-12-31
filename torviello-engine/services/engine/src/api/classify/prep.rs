// Copyright (c) 2026 Torviello.
//! How one model wants its picture: resize the shorter side, crop the centre, then
//! subtract the mean and divide by the deviation. [`AS_TODAY`] does none of it.
use std::borrow::Cow;

use image::imageops::{self, FilterType};
use image::{DynamicImage, ImageBuffer, Pixel};
use serde::{Deserialize, Serialize};

use super::{MAX_DECODE_ALLOC_BYTES, pillow};
use crate::error::{AppError, AppResult};
use crate::runtime::ImageSpec;
use crate::runtime::layout::InputLayout;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResizeFilter {
    #[default]
    Triangle,
    Bicubic,
}

/// Whose resize arithmetic a model wants, when not the engine's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Resample {
    /// Pillow's, and for a JPEG libjpeg-turbo's decode, as Pillow reads it.
    Pillow,
}

/// The preparation a registry entry asks for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImagePrep {
    /// Length of the shorter side before the centre crop; 0 stretches the picture.
    pub resize_shorter: u32,
    pub filter: ResizeFilter,
    pub resample: Option<Resample>,
    /// Per channel, on values already scaled to `[0, 1]`; empty with `std` for none.
    pub mean: Vec<f32>,
    pub std: Vec<f32>,
}

/// Stretch to the model's size and scale to `[0, 1]`.
pub static AS_TODAY: ImagePrep = ImagePrep {
    resize_shorter: 0,
    filter: ResizeFilter::Triangle,
    resample: None,
    mean: Vec::new(),
    std: Vec::new(),
};

impl ImagePrep {
    #[must_use]
    pub fn of(record: &crate::model::ModelRecord) -> Self {
        Self {
            resize_shorter: record.resize_shorter,
            filter: record.resize_filter,
            resample: record.resample,
            mean: record.image_mean.clone(),
            std: record.image_std.clone(),
        }
    }

    /// The size a reduced decode must still cover.
    #[must_use]
    pub const fn cover(&self, spec: ImageSpec) -> ImageSpec {
        if self.resize_shorter == 0 {
            return spec;
        }
        ImageSpec {
            channels: spec.channels,
            height: self.resize_shorter,
            width: self.resize_shorter,
        }
    }

    /// The picture resized and cropped. It comes back untouched when the
    /// preprocessor's own stretch is what the model wants.
    ///
    /// # Errors
    /// `BackendUnavailable` for a channel count other than 1, 3, or 4,
    /// `InvalidInput` when the resized picture would break the decode limit.
    pub(super) fn frame<'a>(
        &self,
        image: &'a DynamicImage,
        spec: ImageSpec,
    ) -> AppResult<Cow<'a, DynamicImage>> {
        // The preprocessor's own stretch is bilinear in the engine's arithmetic.
        let stretches = self.resize_shorter == 0
            && self.filter == ResizeFilter::Triangle
            && self.resample.is_none();
        if stretches || image.width() == 0 || image.height() == 0 {
            return Ok(Cow::Borrowed(image));
        }
        // Converted first, as the preprocessor does, so alpha never takes part.
        Ok(Cow::Owned(match (spec.channels, image) {
            (1, _) if self.resample.is_some() => self.cut(&pillow::luma(image), spec)?.into(),
            (1, DynamicImage::ImageLuma8(pixels)) => self.cut(pixels, spec)?.into(),
            (1, _) => self.cut(&image.to_luma8(), spec)?.into(),
            (3, DynamicImage::ImageRgb8(pixels)) => self.cut(pixels, spec)?.into(),
            (3, _) => self.cut(&image.to_rgb8(), spec)?.into(),
            (4, DynamicImage::ImageRgba8(pixels)) => self.cut(pixels, spec)?.into(),
            (4, _) => self.cut(&image.to_rgba8(), spec)?.into(),
            _ => return Err(AppError::BackendUnavailable),
        }))
    }

    fn cut<P: Pixel<Subpixel = u8> + 'static>(
        &self,
        pixels: &ImageBuffer<P, Vec<u8>>,
        spec: ImageSpec,
    ) -> AppResult<ImageBuffer<P, Vec<u8>>> {
        let resize = |width, height| match self.resample {
            Some(Resample::Pillow) => pillow::resize(pixels, width, height, self.filter),
            None => {
                let filter = match self.filter {
                    ResizeFilter::Triangle => FilterType::Triangle,
                    ResizeFilter::Bicubic => FilterType::CatmullRom,
                };
                imageops::resize(pixels, width, height, filter)
            }
        };
        if self.resize_shorter == 0 {
            return Ok(resize(spec.width, spec.height));
        }
        let (width, height) = pixels.dimensions();
        let short = u64::from(width.min(height));
        let side = |side: u32| u64::from(side) * u64::from(self.resize_shorter) / short;
        let (width, height) = (side(width), side(height));
        // A sliver grows without bound on its long side.
        let bytes = width
            .saturating_mul(height)
            .saturating_mul(u64::from(spec.channels));
        if bytes > MAX_DECODE_ALLOC_BYTES {
            return Err(AppError::InvalidInput);
        }
        let narrow = |side: u64| u32::try_from(side).map_err(|_| AppError::InvalidInput);
        let resized = resize(narrow(width)?, narrow(height)?);
        let x = resized.width().saturating_sub(spec.width) / 2;
        let y = resized.height().saturating_sub(spec.height) / 2;
        Ok(imageops::crop_imm(&resized, x, y, spec.width, spec.height).to_image())
    }

    /// Subtract the mean and divide by the deviation, on one image's floats in `layout`.
    pub(super) fn standardize(&self, data: &mut [f32], channels: usize, layout: InputLayout) {
        if self.mean.is_empty() {
            return;
        }
        let plane = data.len() / channels;
        for (channel, (mean, std)) in self.mean.iter().zip(&self.std).enumerate() {
            let (skip, take, step) = match layout {
                InputLayout::Nchw => (channel * plane, plane, 1),
                InputLayout::ChannelsLast => (channel, plane, channels),
            };
            for value in data.iter_mut().skip(skip).step_by(step).take(take) {
                *value = (*value - mean) / std;
            }
        }
    }
}

#[cfg(test)]
#[path = "prep_tests.rs"]
mod tests;
