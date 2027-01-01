// Copyright (c) 2026 Torviello.
//! `POST /api/models/import`: the upload goes to disk as it arrives, and the
//! engine then imports and tries it. Whatever does not end well is removed, at
//! once or at the next start (FR-7).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::Json;
use axum::body::{Body, HttpBody};
use axum::extract::multipart::Field;
use axum::extract::{FromRequest, Multipart, Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use http_body_util::{BodyExt, Limited};
use tokio::sync::{Mutex, OwnedMutexGuard};
use tokio::time::timeout;

use super::http::{App, problem};
use super::leftovers::{self, Scratch};
use super::sink::Sink;
use crate::application::engine_process::Phase;
use crate::application::import::{self as engine, Engine, Failed};
use crate::domain::import::{FIELD_BYTES, Request as Asked, free_id};
use crate::domain::{listing, onnx};

/// The room a form takes beside its file.
const FORM_BYTES: u64 = 1024 * 1024;
/// How long an upload may send nothing; it holds the one place there is.
pub const IDLE: Duration = Duration::from_secs(30);
const STALLED: &str = "upload_stalled";
const FIELDS: [&str; 5] = ["name", "task", "size", "preparation", "labels"];

pub struct Imports {
    /// Serve's data folder.
    data: PathBuf,
    /// The largest model file taken.
    most: u64,
    /// The longest wait for the next byte.
    pub(super) idle: Duration,
    /// One import at a time.
    busy: Arc<Mutex<()>>,
}

impl Imports {
    #[must_use]
    pub fn new(data: PathBuf, most: u64, idle: Duration) -> Self {
        Self {
            data,
            most,
            idle,
            busy: Arc::default(),
        }
    }
}

/// Why an import is refused.
#[derive(Debug)]
pub struct Refusal {
    status: StatusCode,
    code: &'static str,
    detail: String,
}

impl Refusal {
    #[must_use]
    pub fn detail(&self) -> &str {
        &self.detail
    }

    pub(super) fn file(detail: impl Into<String>) -> Self {
        Self {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            code: "import_refused",
            detail: detail.into(),
        }
    }

    pub(super) fn no_room() -> Self {
        Self::file("There is not enough disk space for this model.")
    }

    pub(super) fn too_large(most: u64) -> Self {
        let most = most >> 20;
        Self::file(format!(
            "The file is larger than the {most} MB a model may have."
        ))
    }

    fn stalled() -> Self {
        Self {
            code: STALLED,
            ..Self::file("The upload stopped. Add the model again.")
        }
    }

    fn restarted() -> Self {
        Self::file(
            "The engine restarted with another model folder while the file arrived. Add the model again.",
        )
    }

    fn away() -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            code: "engine_unavailable",
            detail: "The engine is not running.".to_owned(),
        }
    }

    fn internal() -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: "internal",
            detail: "Serve could not write the model to disk.".to_owned(),
        }
    }

    fn answer(&self) -> Response {
        problem(self.status, self.code, &self.detail)
    }
}

/// What has arrived of the form.
struct Arrived {
    fields: BTreeMap<String, String>,
    sha256: String,
    size_bytes: u64,
}

/// The next part of the form, if it comes in time.
async fn next<T, E>(
    idle: Duration,
    coming: impl Future<Output = Result<T, E>>,
) -> Result<T, Refusal> {
    match timeout(idle, coming).await {
        Ok(came) => came.map_err(|_| cut()),
        Err(_) => Err(Refusal::stalled()),
    }
}

async fn text(mut field: Field<'_>, idle: Duration) -> Result<String, Refusal> {
    let mut bytes = Vec::new();
    while let Some(chunk) = next(idle, field.chunk()).await? {
        if bytes.len() + chunk.len() > FIELD_BYTES {
            return Err(Refusal::file("A field of the form is too long."));
        }
        bytes.extend_from_slice(&chunk);
    }
    String::from_utf8(bytes).map_err(|_| Refusal::file("A field of the form is not text."))
}

fn cut() -> Refusal {
    Refusal::file("The upload ended before it was whole.")
}

async fn receive(
    form: &mut Multipart,
    to: &Path,
    most: u64,
    idle: Duration,
) -> Result<Arrived, Refusal> {
    let mut fields = BTreeMap::new();
    let mut file = None;
    while let Some(mut field) = next(idle, form.next_field()).await? {
        let name = field.name().unwrap_or_default().to_owned();
        if name == "file" && file.is_none() {
            // The name the file came with is not used.
            let mut sink = Sink::create(to, most).await?;
            while let Some(chunk) = next(idle, field.chunk()).await? {
                sink.push(&chunk).await?;
            }
            file = Some(sink.finish().await?);
        } else if FIELDS.contains(&name.as_str()) && !fields.contains_key(&name) {
            fields.insert(name, text(field, idle).await?);
        } else {
            return Err(Refusal::file(
                "The form has a field twice, or one Serve does not know.",
            ));
        }
    }
    let (sha256, size_bytes) = file.ok_or_else(|| Refusal::file("The form has no file."))?;
    Ok(Arrived {
        fields,
        sha256,
        size_bytes,
    })
}

/// Reads and forgets the rest of the form, so that the answer reaches a browser
/// that is still sending.
async fn drain(form: &mut Multipart, idle: Duration) {
    while let Ok(Some(mut field)) = next(idle, form.next_field()).await {
        while let Ok(Some(_)) = next(idle, field.chunk()).await {}
    }
}

/// As [`drain`], for a body that is not read as a form.
pub(super) async fn discard<B: HttpBody + Unpin>(mut body: B, idle: Duration) {
    while let Ok(Some(Ok(_))) = timeout(idle, body.frame()).await {}
}

/// What can be said before anything is read.
async fn admit(
    app: &Arc<App>,
    declared: Option<u64>,
    models: &Path,
) -> Result<OwnedMutexGuard<()>, Refusal> {
    if app.engine.upstream().is_none() {
        return Err(Refusal::away());
    }
    let busy = Arc::clone(&app.imports.busy);
    let held = busy.try_lock_owned().map_err(|_| Refusal {
        status: StatusCode::CONFLICT,
        code: "import_busy",
        detail: "Another model is being added. Try again when it is done.".to_owned(),
    })?;
    // What an earlier import could not remove goes first, in a task that keeps
    // the one place: a page that goes away does not end a removal half way.
    let asked = Arc::clone(app);
    let removal = tokio::spawn(async move {
        let gone = leftovers::forget(&asked.imports.data, &asked.engine, &asked.kept).await;
        (gone, held)
    });
    let (gone, held) = removal.await.map_err(|_| Refusal::internal())?;
    if !gone {
        return Err(Refusal::away());
    }
    let most = app.imports.most;
    if declared.is_some_and(|length| length > most + FORM_BYTES) {
        return Err(Refusal::too_large(most));
    }
    if engine::no_place(&app.engine, app.kept.active().max_loaded_models).await {
        return Err(Refusal::file(engine::NO_PLACE));
    }
    if !super::sink::fits(models, declared.unwrap_or(0)).await {
        return Err(Refusal::no_room());
    }
    Ok(held)
}

pub(super) async fn import(State(app): State<Arc<App>>, request: Request) -> Response {
    let begun = Instant::now();
    let models = app.kept.models();
    let declared = request.body().size_hint().exact();
    let held = match admit(&app, declared, &models).await {
        Ok(held) => held,
        Err(refusal) => {
            discard(request.into_body(), app.imports.idle).await;
            app.log.import_refused(refusal.code);
            return refusal.answer();
        }
    };
    let (most, idle) = (app.imports.most, app.imports.idle);
    let (parts, body) = request.into_parts();
    let limit = usize::try_from(most + FORM_BYTES).unwrap_or(usize::MAX);
    let request = Request::from_parts(parts, Body::new(Limited::new(body, limit)));
    let Ok(mut form) = Multipart::from_request(request, &()).await else {
        app.log.import_refused("import_refused");
        return Refusal::file("The request is not a form with a file.").answer();
    };
    let Ok(scratch) = Scratch::in_models(&app.imports.data, &models, held) else {
        app.log.import_refused("internal");
        return Refusal::internal().answer();
    };
    let arrived = receive(&mut form, &scratch.upload, most, idle).await;
    let outcome = match arrived {
        Err(refusal) => {
            drop(scratch);
            // Who stopped sending gets the answer without being waited for.
            if refusal.code != STALLED {
                drain(&mut form, idle).await;
            }
            Err(refusal)
        }
        // Its own task, so a page that goes away cannot stop it half way.
        Ok(arrived) => tokio::spawn(add(Arc::clone(&app), models, scratch, arrived))
            .await
            .unwrap_or_else(|_| Err(Refusal::internal())),
    };
    match outcome {
        Ok((model, bytes)) => {
            let ms = u64::try_from(begun.elapsed().as_millis()).unwrap_or(u64::MAX);
            app.log.model_imported(bytes, ms);
            (StatusCode::CREATED, Json(model)).into_response()
        }
        Err(refusal) => {
            app.log.import_refused(refusal.code);
            refusal.answer()
        }
    }
}

/// The ids in use: what the engine lists and what has a folder.
fn taken(mut listed: BTreeSet<String>, models: &Path) -> Result<BTreeSet<String>, Refusal> {
    let folders = fs::read_dir(models).map_err(|_| Refusal::internal())?;
    listed.extend(
        folders
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok()),
    );
    Ok(listed)
}

/// The engine gave no answer while the model was being added. Unless Serve has
/// given it up, it is on its way back.
fn interrupted(app: &App) -> Refusal {
    if app.engine.status().state == Phase::Stopped {
        return Refusal::away();
    }
    Refusal::file("The engine restarted or did not answer. Add the model again.")
}

/// Checks the file against its fields, lets the engine import and try it, and
/// removes it again if that fails.
async fn add(
    app: Arc<App>,
    models: PathBuf,
    mut scratch: Scratch,
    arrived: Arrived,
) -> Result<(serde_json::Value, u64), Refusal> {
    let mut asked = Asked::read(&arrived.fields).map_err(Refusal::file)?;
    let upload = scratch.upload.clone();
    let outputs = tokio::task::spawn_blocking(move || {
        fs::File::open(upload).map_or_else(|_| Vec::new(), onnx::outputs)
    })
    .await
    .map_err(|_| Refusal::internal())?;
    let detr = asked.preparation.detector_output.as_deref() == Some("detr");
    let answers = onnx::answers(&outputs, asked.detection, detr);
    asked.name_answers(answers).map_err(Refusal::file)?;
    let engine = Engine::new(&app.engine).ok_or_else(|| interrupted(&app))?;
    let listed = engine.ids().await.ok_or_else(|| interrupted(&app))?;
    let id = free_id(&asked.name, &taken(listed, &models)?);
    if app.kept.models() != models {
        return Err(Refusal::restarted());
    }
    scratch.note_model(&id).map_err(|_| Refusal::internal())?;
    let file = scratch.offer().map_err(|_| Refusal::internal())?;
    let registration = asked.registration(&id, &arrived.sha256, &file);
    let tried = engine
        .import(&id, asked.detection, &registration, &app.log)
        .await;
    if let Err(failed) = tried {
        // `scratch` lives on: the next import waits for the removal to end.
        if !leftovers::forget(&app.imports.data, &app.engine, &app.kept).await {
            app.log.import_left_over();
        }
        // Read after the removal, which waited for the engine that is there now.
        if app.kept.models() != models {
            return Err(Refusal::restarted());
        }
        return Err(match failed {
            Failed::Refused(detail) => Refusal::file(detail),
            Failed::NoEngine => interrupted(&app),
        });
    }
    leftovers::proven(&app.imports.data);
    // From what is known: a list that does not come must not turn a kept model
    // into a failure.
    let model = listing::added(&id, &asked.name, asked.detection, arrived.size_bytes);
    Ok((model, arrived.size_bytes))
}
