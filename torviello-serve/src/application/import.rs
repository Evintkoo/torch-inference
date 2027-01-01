// Copyright (c) 2026 Torviello.
//! What the running engine is asked to import a model, to try it once and to
//! remove it.

use std::collections::BTreeSet;
use std::time::Duration;

use reqwest::{Client, Method, StatusCode, header};
use serde_json::Value;
use tokio::time::timeout;

use super::engine_process::{EngineProcess, Upstream};
use crate::domain::listing;
use crate::infrastructure::log::Log;

/// Hashing and loading a large file take a while.
const LIMIT: Duration = Duration::from_mins(5);
/// How long the end of an engine may take to be seen.
const NOTICED: Duration = Duration::from_secs(2);
/// A black picture of 1 by 1 pixel; the engine brings it to the model's size.
const PICTURE: &[u8] =
    b"\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\x00\x00\x01\x00\x00\
\x00\x01\x08\x02\x00\x00\x00\x90\x77\x53\xde\x00\x00\x00\x0c\x49\x44\x41\x54\x78\x9c\x63\
\x60\x60\x60\x00\x00\x00\x04\x00\x01\xf6\x17\x38\x55\x00\x00\x00\x00\x49\x45\x4e\x44\xae\
\x42\x60\x82";

pub const NO_PLACE: &str =
    "As many models are loaded as the settings allow. Unload one, then add this model.";

/// Whether the engine can load no more, `most` being its limit and 0 none. Asked
/// before a file is taken: the trial run needs a place.
pub async fn no_place(engine: &EngineProcess, most: u32) -> bool {
    if most == 0 {
        return false;
    }
    let Some(listed) = engine.ask("/models").await else {
        return false;
    };
    let entries = listed["data"].as_array().into_iter().flatten();
    let loaded = entries.filter(|one| matches!(listing::state(one), "loaded" | "loading"));
    loaded.count() >= most as usize
}

/// What the engine answered is kept: the person is told less, and the model
/// that could say it again is removed.
fn record(log: &Log, step: &'static str, answer: &Answer) {
    let code = answer.body["code"].as_str().unwrap_or_default();
    log.import_failed(step, answer.status.as_u16(), code);
}

/// Why a model was not imported.
pub enum Failed {
    /// The reason, for the person.
    Refused(String),
    NoEngine,
}

pub struct Engine<'a> {
    process: &'a EngineProcess,
    upstream: Upstream,
    client: Client,
}

struct Answer {
    status: StatusCode,
    body: Value,
}

impl<'a> Engine<'a> {
    /// `None` while no engine runs.
    #[must_use]
    pub fn new(engine: &'a EngineProcess) -> Option<Self> {
        let client = Client::builder().no_proxy().timeout(LIMIT).build().ok()?;
        Some(Self {
            upstream: engine.upstream()?,
            process: engine,
            client,
        })
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        body: Option<(&str, Vec<u8>)>,
    ) -> Result<Answer, Failed> {
        let url = format!("http://127.0.0.1:{}{path}", self.upstream.port);
        let mut request = self
            .client
            .request(method, url)
            .bearer_auth(&self.upstream.token);
        if let Some((kind, bytes)) = body {
            request = request.header(header::CONTENT_TYPE, kind).body(bytes);
        }
        let asked = async {
            let answer = request.send().await.ok()?;
            let status = answer.status();
            let bytes = answer.bytes().await.ok()?;
            let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
            Some(Answer { status, body })
        };
        let mut gone = self.upstream.gone.clone();
        let answer = tokio::select! {
            biased;
            // Nothing goes to a port the engine no longer has.
            _ = gone.changed() => None,
            answer = asked => answer,
        };
        match answer {
            Some(answer) => Ok(answer),
            None => Err(self.lost().await),
        }
    }

    /// The ids of the models the engine lists.
    pub async fn ids(&self) -> Option<BTreeSet<String>> {
        let listed = self.process.ask("/models").await?;
        let entries = listed["data"].as_array()?;
        Some(
            entries
                .iter()
                .filter_map(|entry| entry["model_id"].as_str().map(str::to_owned))
                .collect(),
        )
    }

    /// Registers the model, loads it, runs it once and unloads it.
    ///
    /// # Errors
    /// Why it cannot be used. What the engine holds of it then stays for
    /// [`Self::remove`].
    pub async fn import(
        &self,
        id: &str,
        detection: bool,
        registration: &Value,
        log: &Log,
    ) -> Result<(), Failed> {
        let body = registration.to_string().into_bytes();
        let registered = self
            .send(
                Method::POST,
                "/api/v1/models",
                Some(("application/json", body)),
            )
            .await?;
        if registered.status != StatusCode::CREATED {
            record(log, "register", &registered);
            // The engine's words for what it refuses are written for people.
            let told = [
                StatusCode::BAD_REQUEST,
                StatusCode::PAYLOAD_TOO_LARGE,
                StatusCode::INSUFFICIENT_STORAGE,
            ];
            let detail = registered.body["detail"]
                .as_str()
                .filter(|_| told.contains(&registered.status));
            let detail = detail.unwrap_or("The engine could not take this model.");
            return Err(Failed::Refused(detail.to_owned()));
        }
        let loaded = self
            .send(Method::POST, &format!("/models/{id}/load"), None)
            .await?;
        if !loaded.status.is_success() {
            record(log, "load", &loaded);
            // Another was loaded since the file was taken.
            let detail = if loaded.body["code"] == "model.capacity_exceeded" {
                NO_PLACE
            } else {
                "The engine could not load this file. It may not be a whole ONNX model, or one the engine can run."
            };
            return Err(Failed::Refused(detail.to_owned()));
        }
        self.run(id, detection, log).await?;
        self.send(Method::POST, &format!("/models/{id}/unload"), None)
            .await?;
        Ok(())
    }

    /// One inference, which proves the side of the picture, the task and the
    /// number of names.
    async fn run(&self, id: &str, detection: bool, log: &Log) -> Result<(), Failed> {
        let (route, field) = if detection {
            ("/detect", "image")
        } else {
            ("/classify", "images")
        };
        let mut body = format!(
            "--part\r\ncontent-disposition: form-data; name=\"model_id\"\r\n\r\n{id}\r\n\
             --part\r\ncontent-disposition: form-data; name=\"{field}\"; filename=\"a.png\"\r\n\
             content-type: image/png\r\n\r\n"
        )
        .into_bytes();
        body.extend_from_slice(PICTURE);
        body.extend_from_slice(b"\r\n--part--\r\n");
        let kind = "multipart/form-data; boundary=part";
        let answer = self.send(Method::POST, route, Some((kind, body))).await?;
        if answer.status == StatusCode::OK {
            return Ok(());
        }
        record(log, "trial", &answer);
        Err(Failed::Refused(
            "The model loaded but gave no usable answer. Check the task, the side of the picture and the number of names."
                .to_owned(),
        ))
    }

    /// A call without an answer: the engine went, which the file may have done.
    /// A broken connection is seen before the process is, which is waited for.
    async fn lost(&self) -> Failed {
        let mut gone = self.upstream.gone.clone();
        if timeout(NOTICED, gone.changed()).await.is_ok() {
            return Failed::Refused("The engine stopped while it tried this model.".to_owned());
        }
        Failed::NoEngine
    }

    /// Unloads and deletes the model. `false` when the engine did not do it.
    pub async fn remove(&self, id: &str) -> bool {
        let unload = format!("/models/{id}/unload");
        let _ = self.send(Method::POST, &unload, None).await;
        let delete = format!("/api/v1/models/{id}");
        let answer = self.send(Method::DELETE, &delete, None).await;
        answer.is_ok_and(|answer| {
            answer.status.is_success() || answer.body["code"] == "model.not_found"
        })
    }
}
