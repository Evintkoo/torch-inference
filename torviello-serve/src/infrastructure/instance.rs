// Copyright (c) 2026 Torviello.
//! One Serve for each data folder. A lock says whether one runs; the system
//! frees it when the process ends in any way, so nothing a crash leaves behind
//! counts. The record says where the running one answers.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::settings::usable;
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

const MODELS_LOCK: &str = ".serve-models.lock";

/// The model folders this process holds: its own lock reads as taken to a
/// second look at the same file.
static HELD: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

fn held() -> MutexGuard<'static, Vec<PathBuf>> {
    HELD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One folder, however its path is spelled.
fn real(folder: &Path) -> PathBuf {
    fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf())
}

/// A model folder, held for as long as this Serve keeps its models there.
pub struct ModelFolder {
    pub path: PathBuf,
    real: PathBuf,
    _lock: File,
}

impl Drop for ModelFolder {
    fn drop(&mut self) {
        let mut held = held();
        if let Some(at) = held.iter().position(|one| *one == self.real) {
            held.swap_remove(at);
        }
    }
}

/// Why a model folder cannot be had.
pub enum NoModels {
    Unreachable,
    /// It is there, and nothing can be written to it.
    Unwritable,
    /// Another Serve holds it.
    Taken,
}

/// Makes the folder if it is not there, and takes it for this Serve. A file
/// system that cannot lock is used without.
///
/// # Errors
/// The folder cannot be reached or written to, or another Serve holds it.
pub fn hold_models(folder: &Path) -> Result<ModelFolder, NoModels> {
    let refused = || {
        if folder.is_dir() {
            NoModels::Unwritable
        } else {
            NoModels::Unreachable
        }
    };
    usable(folder).map_err(|_| refused())?;
    let mut options = OpenOptions::new();
    options.create(true).truncate(false).write(true);
    let lock = options
        .open(folder.join(MODELS_LOCK))
        .map_err(|_| refused())?;
    if matches!(lock.try_lock(), Err(TryLockError::WouldBlock)) {
        return Err(NoModels::Taken);
    }
    let real = real(folder);
    held().push(real.clone());
    Ok(ModelFolder {
        path: folder.to_path_buf(),
        real,
        _lock: lock,
    })
}

/// Whether another Serve holds the model folder: nothing in it is then this
/// one's to remove. Makes nothing.
#[must_use]
pub fn held_by_another(folder: &Path) -> bool {
    if held().contains(&real(folder)) {
        return false;
    }
    let lock = OpenOptions::new()
        .write(true)
        .open(folder.join(MODELS_LOCK));
    lock.is_ok_and(|lock| matches!(lock.try_lock(), Err(TryLockError::WouldBlock)))
}
