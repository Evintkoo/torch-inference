// Copyright (c) 2026 Torviello.
//! Environment overrides and their parsing for `Config`.
use std::env;

use crate::error::{AppError, AppResult};

/// `TORCH_EXIT_ON_STDIN_CLOSE`: stop when standard input ends (default false).
///
/// # Errors
/// `InvalidInput` for a value other than `true` or `false`.
pub fn exit_on_stdin_close() -> AppResult<bool> {
    Ok(env_bool("TORCH_EXIT_ON_STDIN_CLOSE")?.unwrap_or(false))
}

pub(super) fn env_bool(name: &str) -> AppResult<Option<bool>> {
    match env::var(name) {
        Ok(value) => parse_bool(&value),
        Err(_) => Ok(None),
    }
}

/// The accepted boolean grammar for env overrides; split from `env_bool` so
/// tests can exercise it without mutating process state (`set_var` is not
/// callable from safe code in edition 2024, and the workspace forbids
/// unsafety).
pub(super) fn parse_bool(value: &str) -> AppResult<Option<bool>> {
    match value {
        "true" => Ok(Some(true)),
        "false" => Ok(Some(false)),
        _ => Err(AppError::InvalidInput),
    }
}

pub(super) fn env_allowlist(name: &str) -> AppResult<Option<Vec<String>>> {
    match env::var(name) {
        Ok(value) => parse_allowlist(&value),
        Err(_) => Ok(None),
    }
}

/// Comma-separated allowlist parsing; split from `env_allowlist` for the same
/// reason as `parse_bool`.
pub(super) fn parse_allowlist(value: &str) -> AppResult<Option<Vec<String>>> {
    let hosts: Vec<String> = value
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(str::to_owned)
        .collect();
    if hosts.is_empty() {
        return Err(AppError::InvalidInput);
    }
    Ok(Some(hosts))
}

pub(super) fn default_allowlist() -> Vec<String> {
    vec![
        "huggingface.co".to_owned(),
        "cdn-lfs.huggingface.co".to_owned(),
        "*.hf.co".to_owned(),
        "models.torviello.local".to_owned(),
    ]
}

pub(super) fn env_parse<T>(name: &str) -> AppResult<Option<T>>
where
    T: std::str::FromStr,
{
    match env::var(name) {
        Ok(value) => parse_value(&value).map(Some),
        Err(_) => Ok(None),
    }
}

/// `FromStr` parsing with the config error mapping; split from `env_parse` for
/// the same reason as `parse_bool`.
pub(super) fn parse_value<T: std::str::FromStr>(value: &str) -> AppResult<T> {
    value.parse().map_err(|_| AppError::InvalidInput)
}

/// One inference per logical core unless configured otherwise.
pub(super) fn default_permits() -> usize {
    std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get)
}
