// Copyright (c) 2026 Torviello.
//! The models and their state: what the engine says, and while it does not
//! answer, what was last heard or what is on disk.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use serde::Deserialize;
use serde_json::{Value, json};

use super::settings::Store;
use crate::application::engine_process::{EngineProcess, Phase};
use crate::domain::catalog::Catalog;
use crate::domain::listing;

/// What the engine listed, and its download status by id.
#[derive(Clone, Default)]
struct Heard {
    summaries: Vec<Value>,
    jobs: BTreeMap<String, Value>,
}

pub struct Inventory {
    /// Says where the models are.
    kept: Arc<Store>,
    /// What was last heard, and when the engine that said it was started.
    last: Mutex<Option<(Option<u64>, Heard)>>,
}

/// The entries of the engine's file of the person's own models.
#[derive(Deserialize)]
struct UserFile {
    #[serde(default)]
    models: Vec<UserModel>,
}

#[derive(Deserialize)]
struct UserModel {
    id: String,
    display_name: Option<String>,
    task: String,
}

/// The length of the model's file, when its record and the file are both there
/// and agree.
fn length(models: &Path, id: &str) -> Option<u64> {
    let folder = models.join(id);
    let record = fs::read(folder.join("manifest.json")).ok()?;
    let record: Value = serde_json::from_slice(&record).ok()?;
    let length = fs::metadata(folder.join("asset.bin")).ok()?.len();
    (record["size_bytes"].as_u64() == Some(length)).then_some(length)
}

/// Whether a model's file is there and whole; `size` is what the catalog says.
#[must_use]
pub fn installed(models: &Path, id: &str, size: Option<u64>) -> bool {
    length(models, id).is_some_and(|length| size.is_none_or(|size| size == length))
}

/// The models the engine is downloading, or failed to; only these have more to
/// say than the list does.
fn needs_job(summary: &Value) -> Option<&str> {
    let state = listing::state(summary);
    (state == "downloading" || state == "failed").then(|| summary["model_id"].as_str())?
}

async fn ask(engine: &EngineProcess) -> Option<Heard> {
    let listed = engine.ask("/models").await?;
    let summaries = listed["data"].as_array()?.clone();
    let mut jobs = BTreeMap::new();
    for id in summaries.iter().filter_map(needs_job) {
        if let Some(job) = engine.ask(&format!("/models/{id}/status")).await {
            jobs.insert(id.to_owned(), job["data"].clone());
        }
    }
    Some(Heard { summaries, jobs })
}

impl Inventory {
    #[must_use]
    pub fn new(kept: Arc<Store>) -> Self {
        Self {
            kept,
            last: Mutex::new(None),
        }
    }

    /// The person's models as their file on disk has them.
    fn own_on_disk(&self) -> Vec<Value> {
        let models = self.kept.models();
        let file = models.join("user-models.toml");
        let own = fs::read_to_string(file)
            .ok()
            .and_then(|text| toml::from_str::<UserFile>(&text).ok());
        let own = own.into_iter().flat_map(|file| file.models);
        own.map(|model| {
            let size = length(&models, &model.id);
            json!({
                "model_id": model.id, "display_name": model.display_name,
                "task": model.task, "size_bytes": size,
                "locally_available": size.is_some(),
            })
        })
        .collect()
    }

    /// Every model as `/api/models` lists it.
    pub async fn models(&self, catalog: &Catalog, engine: &EngineProcess) -> Vec<Value> {
        let asked = engine.status().started_at;
        let heard = if let Some(heard) = ask(engine).await {
            *self.last.lock().unwrap_or_else(PoisonError::into_inner) =
                Some((asked, heard.clone()));
            Some(heard)
        } else {
            // A running engine that is slow to answer keeps what it said; one
            // that is not running has nothing loaded and downloads nothing, and
            // one started anew has said none of it.
            let status = engine.status();
            let last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
            last.as_ref()
                .filter(|(said_by, _)| {
                    status.state == Phase::Running && *said_by == status.started_at
                })
                .map(|(_, heard)| heard.clone())
        };
        let heard = heard.unwrap_or_else(|| Heard {
            summaries: self.own_on_disk(),
            jobs: BTreeMap::new(),
        });
        let folder = self.kept.models();
        let installed = |id: &str| {
            let size = catalog.find(id).map(|entry| entry.files[0].size_bytes);
            installed(&folder, id, size)
        };
        listing::models(
            catalog,
            &heard.summaries,
            &heard.jobs,
            &engine.outcomes().clone(),
            installed,
        )
    }
}
