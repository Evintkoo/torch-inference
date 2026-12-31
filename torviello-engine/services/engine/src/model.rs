// Copyright (c) 2026 Torviello.
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::api::classify::prep::{Resample, ResizeFilter};
use crate::auth::Principal;
use crate::error::{AppError, AppResult};
use crate::runtime::{DetectorOutput, ONNX_FORMAT, TASK_DETECTION};

const MAX_MODEL_ID_BYTES: usize = 128;
/// Names the engine keeps for itself in the model folder, so never a user's model id.
const RESERVED_IDS: [&str; 3] = ["import", "user-models.toml", "user-models.toml.tmp"];

/// Who wrote an entry: the registry file shipped with the engine names where to
/// download from; a model added over the API has no source address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origin {
    Shipped,
    User,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelRecord {
    pub id: String,
    pub version: String,
    pub content_hash: String,
    pub source_url: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default = "default_task")]
    pub task: String,
    #[serde(default = "default_format")]
    pub format: String,
    #[serde(default)]
    pub size_bytes: u64,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub backend_requirements: Vec<String>,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default = "default_input_channels")]
    pub input_channels: u32,
    #[serde(default = "default_input_height")]
    pub input_height: u32,
    #[serde(default = "default_input_width")]
    pub input_width: u32,
    /// Shorter side in pixels before the centre crop; 0 stretches the picture.
    #[serde(default)]
    pub resize_shorter: u32,
    #[serde(default)]
    pub resize_filter: ResizeFilter,
    /// `"pillow"` prepares the picture as Pillow does; left out means the engine's own way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resample: Option<Resample>,
    /// Per channel, subtracted after scaling to 0..1; empty for none.
    #[serde(default)]
    pub image_mean: Vec<f32>,
    /// Per channel divisor that goes with `image_mean`.
    #[serde(default)]
    pub image_std: Vec<f32>,
    /// What a detection model answers with; left out means rows.
    #[serde(default)]
    pub detector_output: Option<DetectorOutput>,
    /// Sample rate in Hz the audio models expect; audio is resampled to it.
    #[serde(default = "default_sample_rate")]
    pub sample_rate: u32,
    /// Language the model transcribes, reported by `/stt`.
    #[serde(default)]
    pub language: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ModelRegistry {
    models: Vec<ModelRecord>,
}

#[derive(Debug, Clone, Deserialize)]
struct RegistryFile {
    #[serde(default)]
    models: Vec<ModelRecord>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AuditEvent {
    pub action: String,
    pub actor: String,
    pub model_id: String,
}

impl ModelRegistry {
    pub fn from_path(path: &Path) -> AppResult<Self> {
        Self::read(path, Origin::Shipped)
    }

    pub(crate) fn read(path: &Path, origin: Origin) -> AppResult<Self> {
        let text = std::fs::read_to_string(path).map_err(|error| {
            let reason = error.kind();
            tracing::error!(
                event = "registry_unreadable",
                %reason,
                "model registry could not be read"
            );
            AppError::InvalidInput
        })?;
        let file: RegistryFile = toml::from_str(&text).map_err(|error| {
            // The message and line only: the source snippet would copy the file.
            let line = error
                .span()
                .and_then(|span| text.get(..span.start))
                .map(|before| before.matches('\n').count() + 1);
            let reason = error.message();
            tracing::error!(
                event = "registry_unreadable",
                %reason,
                line,
                "model registry could not be read"
            );
            AppError::InvalidInput
        })?;
        let mut registry = Self::default();
        for record in file.models {
            Self::check(&record, origin)?;
            if registry.find(&record.id).is_some() {
                return Err(AppError::InvalidInput);
            }
            registry.models.push(record);
        }
        Ok(registry)
    }

    pub fn register(
        &mut self,
        principal: &Principal,
        record: ModelRecord,
    ) -> AppResult<AuditEvent> {
        Self::validate(&record)?;
        if self.find(&record.id).is_some() {
            return Err(AppError::InvalidInput);
        }
        self.models.push(record.clone());
        Ok(AuditEvent {
            action: "register".to_owned(),
            actor: principal.actor.clone(),
            model_id: record.id,
        })
    }

    pub fn update(&mut self, principal: &Principal, record: ModelRecord) -> AppResult<AuditEvent> {
        Self::validate(&record)?;
        let Some(existing) = self.models.iter_mut().find(|item| item.id == record.id) else {
            return Err(AppError::NotFound);
        };
        *existing = record.clone();
        Ok(AuditEvent {
            action: "update".to_owned(),
            actor: principal.actor.clone(),
            model_id: record.id,
        })
    }

    pub fn delete(&mut self, principal: &Principal, id: &str) -> AppResult<AuditEvent> {
        let before = self.models.len();
        self.models.retain(|item| item.id != id);
        if self.models.len() == before {
            return Err(AppError::NotFound);
        }
        Ok(AuditEvent {
            action: "delete".to_owned(),
            actor: principal.actor.clone(),
            model_id: id.to_owned(),
        })
    }

    #[must_use]
    pub fn find(&self, id: &str) -> Option<&ModelRecord> {
        self.models.iter().find(|item| item.id == id)
    }

    #[must_use]
    pub fn all(&self) -> &[ModelRecord] {
        &self.models
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.models.is_empty()
    }

    pub(crate) fn from_records(models: Vec<ModelRecord>) -> Self {
        Self { models }
    }

    fn validate(record: &ModelRecord) -> AppResult<()> {
        Self::check(record, Origin::Shipped)
    }

    fn check(record: &ModelRecord, origin: Origin) -> AppResult<()> {
        let Some(reason) = refusal(record, origin) else {
            return Ok(());
        };
        tracing::error!(
            event = "registry_entry_refused",
            model_id = %record.id,
            reason,
            "model registry entry refused"
        );
        Err(AppError::InvalidInput)
    }
}

/// Why `record` cannot be registered, naming the key.
pub(crate) fn refusal(record: &ModelRecord, origin: Origin) -> Option<&'static str> {
    let side = 1..=4096;
    let labels: std::collections::BTreeSet<_> = record.labels.iter().collect();
    if !valid_model_id(&record.id) {
        Some(
            "id must be 1 to 128 letters, digits, '.', '_' or '-', starting with a letter or digit",
        )
    } else if origin == Origin::User
        && RESERVED_IDS
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&record.id))
    {
        Some("id is a name the engine keeps for itself")
    } else if origin == Origin::User && windows_cannot_keep(&record.id) {
        Some(
            "id cannot name a folder on Windows: a device name such as con or nul, or a trailing dot",
        )
    } else if record.version.is_empty() {
        Some("version must not be empty")
    } else if record.task.is_empty() {
        Some("task must not be empty")
    } else if record.format.is_empty() {
        Some("format must not be empty")
    } else if !valid_sha256(&record.content_hash) {
        Some("content_hash must be \"sha256:\" and 64 hex digits")
    } else if origin == Origin::Shipped && !record.source_url.starts_with("https://") {
        Some("source_url must start with https://")
    } else if origin == Origin::User && !record.source_url.is_empty() {
        Some("source_url must be empty for a model added over the API")
    } else if !(1..=4).contains(&record.input_channels) {
        Some("input_channels must be from 1 to 4")
    } else if !side.contains(&record.input_height) {
        Some("input_height must be from 1 to 4096")
    } else if !side.contains(&record.input_width) {
        Some("input_width must be from 1 to 4096")
    } else if !(8_000..=96_000).contains(&record.sample_rate) {
        Some("sample_rate must be from 8000 to 96000")
    } else if record.labels.len() > 1024 || record.labels.iter().any(String::is_empty) {
        Some("labels must be at most 1024 names, none empty")
    } else if labels.len() != record.labels.len() {
        Some("labels must not repeat")
    } else {
        image_prep_refusal(record).or_else(|| detector_output_refusal(record))
    }
}

/// Why the image preparation keys of `record` cannot be applied, naming the key.
/// A crop must fit inside the resized picture, and would shift a detector's boxes.
/// Mean and deviation come together, one of each per channel.
#[must_use]
pub fn image_prep_refusal(record: &ModelRecord) -> Option<&'static str> {
    let shorter = record.resize_shorter;
    let input_side = record.input_height.max(record.input_width);
    let (mean, std) = (&record.image_mean, &record.image_std);
    let channels = record.input_channels as usize;
    if shorter != 0 && record.task == TASK_DETECTION {
        Some("resize_shorter must be 0 for a detection model: a crop would move its boxes")
    } else if shorter != 0 && !(input_side..=4096).contains(&shorter) {
        Some("resize_shorter must be 0, or from the larger input side up to 4096")
    } else if record.resample.is_some() && !matches!(channels, 1 | 3) {
        // Pillow premultiplies alpha before it resizes; the engine does not.
        Some("resample = \"pillow\" needs input_channels 1 or 3")
    } else if mean.is_empty() && std.is_empty() {
        None
    } else if mean.is_empty() || std.is_empty() {
        Some("image_mean and image_std must be given together")
    } else if mean.len() != channels {
        Some("image_mean must have one value per input channel")
    } else if std.len() != channels {
        Some("image_std must have one value per input channel")
    } else if !mean.iter().all(|value| value.is_finite()) {
        Some("image_mean must be finite")
    } else if !std.iter().all(|value| value.is_finite() && *value > 0.0) {
        Some("image_std must be greater than zero")
    } else {
        None
    }
}

/// Why `detector_output` cannot be applied: only a detector has one, and only the
/// ONNX adapter can find a graph's outputs by name.
fn detector_output_refusal(record: &ModelRecord) -> Option<&'static str> {
    let output = record.detector_output?;
    if record.task != TASK_DETECTION {
        Some("detector_output must be left out unless task is \"detection\"")
    } else if output == DetectorOutput::Detr && record.format != ONNX_FORMAT {
        Some("detector_output = \"detr\" needs format = \"onnx\"")
    } else {
        None
    }
}

fn default_task() -> String {
    "classification".to_owned()
}

fn default_format() -> String {
    "torchscript".to_owned()
}

pub(crate) fn default_input_channels() -> u32 {
    3
}

pub(crate) fn default_input_height() -> u32 {
    32
}

pub(crate) fn default_input_width() -> u32 {
    32
}

pub(crate) fn default_sample_rate() -> u32 {
    16_000
}

pub fn validate_model_id(id: &str) -> AppResult<()> {
    if valid_model_id(id) {
        return Ok(());
    }
    Err(AppError::InvalidModelName)
}

fn valid_model_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_MODEL_ID_BYTES
        && id
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_alphanumeric())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

/// Windows keeps the device names for itself, whatever ending follows, and drops
/// a trailing dot from a name. Refused on every system, so that a model folder
/// can be moved between them.
fn windows_cannot_keep(id: &str) -> bool {
    let stem = id
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let numbered = stem
        .strip_prefix("com")
        .or_else(|| stem.strip_prefix("lpt"))
        .is_some_and(|number| number.len() == 1 && number.bytes().all(|b| b.is_ascii_digit()));
    id.ends_with('.') || numbered || matches!(stem.as_str(), "con" | "prn" | "aux" | "nul")
}

fn valid_sha256(value: &str) -> bool {
    value.strip_prefix("sha256:").is_some_and(|digest| {
        digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    crate::asset::hex_digest(&Sha256::digest(bytes))
}

pub fn verify_integrity(expected: &str, bytes: &[u8]) -> AppResult<()> {
    if expected != sha256_hex(bytes) {
        return Err(AppError::Forbidden);
    }
    Ok(())
}

pub fn download_url(url: &str) -> AppResult<&str> {
    if url.starts_with("https://") {
        return Ok(url);
    }
    Err(AppError::InvalidInput)
}

#[must_use]
pub fn activation_requires_checksum(record: &ModelRecord) -> bool {
    record.content_hash.starts_with("sha256:")
}

#[cfg(test)]
mod tests;
