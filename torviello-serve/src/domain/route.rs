// Copyright (c) 2026 Torviello.
//! Which engine calls Serve passes on (FR-3). The path is compared as it was
//! sent: nothing encoded is decoded, so nothing can turn into another path.

/// What a listed call is for; only the first two are timed and shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    Classify,
    Detect,
    Model,
}

/// The call and the engine's path for it, if `path` under `/engine` is listed.
#[must_use]
pub fn listed<'a>(method: &str, path: &'a str) -> Option<(Call, &'a str)> {
    let engine = path.strip_prefix("/engine")?;
    let parts: Vec<&str> = engine.strip_prefix('/')?.split('/').collect();
    let call = match (method, parts.as_slice()) {
        ("POST", ["classify"]) => Call::Classify,
        ("POST", ["detect"]) => Call::Detect,
        ("POST" | "DELETE", ["models", id, "download"])
        | ("POST", ["models", id, "load" | "unload"])
        | ("DELETE", ["api", "v1", "models", id])
            if model_id(id) =>
        {
            Call::Model
        }
        _ => return None,
    };
    Some((call, engine))
}

/// The engine's own rule for a model's id.
fn model_id(id: &str) -> bool {
    id.len() <= 128
        && id.starts_with(|first: char| first.is_ascii_alphanumeric())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}
