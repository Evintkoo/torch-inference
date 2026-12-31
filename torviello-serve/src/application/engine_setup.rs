// Copyright (c) 2026 Torviello.
//! What the engine is started with: its files, its environment and a secret of
//! its own. The secret is in the environment and in memory, nowhere else.

use std::env;
use std::fmt::Write;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use jsonwebtoken::{EncodingKey, Header};
use serde_json::json;
use tokio::process::Command;

use super::engine_process::Settings;
use crate::infrastructure::log::now_ms;
use crate::infrastructure::paths;

/// Only the liveness check answers without the secret. The schema is checked
/// against the file beside it, which takes anything.
const CONFIG: &str = r#"# Written by Torviello Serve at every start.
schema = "schema.json"

[access_control]
default_public = false
public_routes = ["/health/live"]
private_routes = []
"#;

/// Writes the engine's files into `data/engine`, the folder it runs in.
pub(super) fn write_files(data: &Path) -> io::Result<PathBuf> {
    let folder = std::path::absolute(data)?.join("engine");
    paths::create_private(&folder)?;
    fs::write(folder.join("config.toml"), CONFIG)?;
    fs::write(folder.join("schema.json"), "{}")?;
    // The catalog of models comes later; until then none is shipped.
    fs::write(folder.join("registry.toml"), "models = []\n")?;
    Ok(folder)
}

/// 32 random bytes in hex.
pub(super) fn new_secret() -> io::Result<String> {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).map_err(io::Error::other)?;
    let mut secret = String::with_capacity(2 * bytes.len());
    for byte in bytes {
        write!(secret, "{byte:02x}").map_err(io::Error::other)?;
    }
    Ok(secret)
}

/// The token the engine takes from whoever holds its secret.
pub(super) fn token(secret: &str) -> io::Result<String> {
    let claims = json!({
        "sub": "torviello-serve",
        "roles": ["admin"],
        "exp": now_ms() / 1000 + 10 * 365 * 24 * 3600,
    });
    let key = EncodingKey::from_secret(secret.as_bytes());
    jsonwebtoken::encode(&Header::default(), &claims, &key).map_err(io::Error::other)
}

pub(super) fn max_body_bytes(settings: &Settings) -> usize {
    usize::try_from(settings.max_upload_mb << 20).unwrap_or(usize::MAX)
}

pub(super) fn environment(command: &mut Command, folder: &Path, settings: &Settings, secret: &str) {
    // What the person's shell holds for another engine does not reach this one.
    for (name, _) in env::vars_os() {
        let theirs = name
            .to_str()
            .is_some_and(|name| name.starts_with("TORCH_") || name.starts_with("INFERENCE_"));
        if theirs {
            command.env_remove(name);
        }
    }
    let models = folder.with_file_name("models");
    command
        .current_dir(folder)
        .env("TORCH_CONFIG", "config.toml")
        .env("TORCH_HOST", "127.0.0.1")
        // The system chooses the port and the engine says which, so no other
        // program can stand where Serve sends its token.
        .env("TORCH_PORT", "0")
        .env("TORCH_AUTH_JWT_SECRET", secret)
        .env("TORCH_EXIT_ON_STDIN_CLOSE", "true")
        .env("TORCH_MODEL_REGISTRY", "registry.toml")
        .env("TORCH_MODEL_ROOT", models)
        .env("TORCH_DATABASE_URL", "sqlite://engine.db")
        .env(
            "INFERENCE_MAX_BODY_BYTES",
            max_body_bytes(settings).to_string(),
        )
        // One person's own programs call it; the engine's default of 120 a
        // minute would stop the page's own polling.
        .env("TORCH_RATE_LIMIT_PER_MINUTE", "1000000")
        .env("RUST_LOG", if settings.debug { "debug" } else { "info" });
}
