// Copyright (c) 2026 Torviello.
//! Schema validation of the configuration file.
use std::path::Path;

use crate::error::{AppError, AppResult};

pub(super) fn validate_against_schema(text: &str, path: &Path) -> AppResult<()> {
    let raw: toml::Value = toml::from_str(text).map_err(|_| AppError::InvalidInput)?;
    let schema_ref = raw
        .get("schema")
        .and_then(toml::Value::as_str)
        .ok_or(AppError::InvalidInput)?;
    // Walk the ancestors of the canonical config path: a relative spelling
    // such as `../../config/default.toml` has ancestors that never reach the
    // directory the schema path is relative to.
    let config_path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let schema_path = std::iter::once(Path::new(schema_ref).to_path_buf())
        .chain(
            config_path
                .ancestors()
                .skip(1)
                .map(|ancestor| ancestor.join(schema_ref)),
        )
        .find(|candidate| candidate.exists())
        .ok_or(AppError::InvalidInput)?;
    let schema_text = std::fs::read_to_string(&schema_path).map_err(|_| AppError::InvalidInput)?;
    let schema: serde_json::Value =
        serde_json::from_str(&schema_text).map_err(|_| AppError::InvalidInput)?;
    let instance = serde_json::to_value(&raw).map_err(|_| AppError::InvalidInput)?;
    let validator = jsonschema::validator_for(&schema).map_err(|_| AppError::InvalidInput)?;
    if validator.is_valid(&instance) {
        Ok(())
    } else {
        Err(AppError::InvalidInput)
    }
}
