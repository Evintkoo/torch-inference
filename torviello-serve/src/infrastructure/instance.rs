// Copyright (c) 2026 Torviello.
//! One Serve for each data folder. A lock says whether one runs; the system
//! frees it when the process ends in any way, so nothing a crash leaves behind
//! counts. The record says where the running one answers.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

const RECORD: &str = "serve.json";

/// Held for as long as this Serve runs.
pub struct Instance {
    _lock: File,
}

/// `None` when another Serve holds the folder.
pub fn claim(folder: &Path) -> io::Result<Option<Instance>> {
    let mut options = OpenOptions::new();
    options.create(true).truncate(false).write(true);
    let lock = options.open(folder.join("serve.lock"))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => return Ok(None),
        Err(TryLockError::Error(error)) => return Err(error),
    }
    // What the last one recorded is no longer true.
    match fs::remove_file(folder.join(RECORD)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(Some(Instance { _lock: lock })),
    }
}

/// Written whole or not at all.
pub fn write_record(folder: &Path, port: u16) -> io::Result<()> {
    let new = folder.join("serve.json.new");
    fs::write(&new, json!({ "port": port }).to_string())?;
    fs::rename(new, folder.join(RECORD))
}

/// The port of the running Serve, once it has recorded it and answers there.
pub async fn running_port(folder: &Path) -> Option<u16> {
    let record: Value = serde_json::from_slice(&fs::read(folder.join(RECORD)).ok()?).ok()?;
    let port = u16::try_from(record["port"].as_u64()?).ok()?;
    answers(port).await.then_some(port)
}

async fn answers(port: u16) -> bool {
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(1))
        .build();
    let Ok(client) = client else { return false };
    let asked = client
        .get(format!("http://127.0.0.1:{port}/api/status"))
        .send()
        .await;
    let Ok(answer) = asked else { return false };
    let Ok(body) = answer.bytes().await else {
        return false;
    };
    serde_json::from_slice::<Value>(&body)
        .is_ok_and(|status| status["serve_version"].is_string() && status["port"] == port)
}
