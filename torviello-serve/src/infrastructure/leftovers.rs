// Copyright (c) 2026 Torviello.
//! What an import puts on disk, and how it goes again. Serve names its files so
//! that they can be told from everybody else's, and notes a model that is not
//! yet proven, so that the next start removes what an ended Serve left.

use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::paths;
use super::settings::Store;
use crate::application::engine_process::{EngineProcess, Phase};
use crate::application::import::Engine;
use crate::domain::import::made_id;

/// How long a start waits for an earlier engine to let go of the model folder.
const ENGINE_GONE: Duration = Duration::from_secs(6);
/// The note of the model being tried, in the data folder.
const PENDING: &str = "import-pending.json";
/// Serve's own folder in the model folder, for the upload.
const UPLOADS: &str = ".serve-upload";
/// Every file Serve puts in the engine's import folder starts with this.
const OFFERED: &str = "serve-import-";
const LIST: &str = "user-models.toml";

/// The files of one import. Dropping it removes what is still there; the
/// engine's copy goes by the engine.
pub(super) struct Scratch {
    pub(super) upload: PathBuf,
    offered: PathBuf,
}

impl Scratch {
    pub(super) fn in_models(models: &Path) -> io::Result<Self> {
        let uploads = models.join(UPLOADS);
        let imports = models.join("import");
        paths::create_private(&uploads)?;
        paths::create_private(&imports)?;
        let mut bytes = [0_u8; 8];
        getrandom::fill(&mut bytes).map_err(io::Error::other)?;
        let number = u64::from_le_bytes(bytes);
        Ok(Self {
            upload: uploads.join(format!("{number:016x}.onnx")),
            offered: imports.join(format!("{OFFERED}{number:016x}.onnx")),
        })
    }

    /// Puts the upload where the engine takes it from, and gives its name. The
    /// engine moves a second name of the file, not the upload itself.
    pub(super) fn offer(&mut self) -> io::Result<String> {
        if fs::hard_link(&self.upload, &self.offered).is_err() {
            fs::rename(&self.upload, &self.offered)?;
        }
        let name = self.offered.file_name().and_then(|name| name.to_str());
        name.map(str::to_owned)
            .ok_or_else(|| io::ErrorKind::InvalidData.into())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        for file in [&self.upload, &self.offered] {
            let _ = fs::remove_file(file);
        }
    }
}

pub(super) fn note(data: &Path, models: &Path, id: &str) -> io::Result<()> {
    let new = data.join("import-pending.json.new");
    let mut file = File::create(&new)?;
    file.write_all(
        json!({"model_dir": models, "id": id})
            .to_string()
            .as_bytes(),
    )?;
    file.sync_all()?;
    fs::rename(new, data.join(PENDING))
}

/// The model noted last is proven and stays.
pub(super) fn proven(data: &Path) {
    let _ = fs::remove_file(data.join(PENDING));
}

fn noted(data: &Path) -> Option<(PathBuf, String)> {
    let note: Value = serde_json::from_slice(&fs::read(data.join(PENDING)).ok()?).ok()?;
    let models = PathBuf::from(note["model_dir"].as_str()?);
    let id = note["id"].as_str()?;
    (models.is_absolute() && made_id(id)).then(|| (models, id.to_owned()))
}

/// Removes the files that carry Serve's name.
fn sweep(models: &Path) {
    let _ = fs::remove_dir_all(models.join(UPLOADS));
    let named = |folder: &str, ours: fn(&str) -> bool| {
        let entries = fs::read_dir(models.join(folder)).into_iter().flatten();
        for entry in entries.flatten() {
            if entry.file_name().to_str().is_some_and(ours) {
                let _ = fs::remove_file(entry.path());
            }
        }
    };
    named("import", |name| name.starts_with(OFFERED));
    // As the engine holds it while checking.
    named(".staging", |name| {
        name.starts_with("import-") && name.contains(&format!("~{OFFERED}"))
    });
}

/// Removes a model from the engine's list and folder. Only while no engine runs
/// on them.
fn remove(models: &Path, id: &str) -> io::Result<()> {
    let list = models.join(LIST);
    if let Ok(text) = fs::read_to_string(&list) {
        let mut table: toml::Table = toml::from_str(&text).map_err(io::Error::other)?;
        if let Some(toml::Value::Array(entries)) = table.get_mut("models") {
            entries.retain(|entry| entry.get("id").and_then(toml::Value::as_str) != Some(id));
        }
        let new = models.join("user-models.toml.tmp");
        // The folder may be shared: a link standing at this name is removed,
        // never written through.
        match fs::remove_file(&new) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let mut file = File::create_new(&new)?;
        file.write_all(
            toml::to_string(&table)
                .map_err(io::Error::other)?
                .as_bytes(),
        )?;
        file.sync_all()?;
        fs::rename(new, &list)?;
    }
    match fs::remove_dir_all(models.join(id)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// An engine holds a lock on its model folder for as long as it runs; one whose
/// Serve has just ended is still there for a moment.
async fn engine_gone(models: &Path) {
    let Ok(lock) = File::open(models.join(".staging/.owners")) else {
        return;
    };
    let begun = Instant::now();
    while lock.try_lock().is_err() && begun.elapsed() < ENGINE_GONE {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Removes what an earlier run of Serve left, before the engine starts.
pub async fn clear(data: &Path, models: &Path) {
    if let Some((noted_in, id)) = noted(data) {
        engine_gone(&noted_in).await;
        sweep(&noted_in);
        if remove(&noted_in, &id).is_ok() {
            proven(data);
        }
    }
    sweep(models);
}

/// Removes the noted model, through the engine that holds it while there is one.
/// `false` when the model is still there.
pub(super) async fn forget(data: &Path, engine: &EngineProcess, kept: &Store) -> bool {
    let Some((models, id)) = noted(data) else {
        return true;
    };
    let begun = Instant::now();
    // An engine that the file made crash is waited for.
    while begun.elapsed() < Duration::from_mins(2) {
        let removed = match Engine::new(engine) {
            // Asked after the engine is in hand, so that the folder is its own.
            // One that works on another folder knows nothing of the model.
            Some(running) if kept.models() == models => running.remove(&id).await,
            Some(_) => remove(&models, &id).is_ok(),
            None => engine.status().state == Phase::Stopped && remove(&models, &id).is_ok(),
        };
        if removed {
            sweep(&models);
            proven(data);
            return true;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    false
}
