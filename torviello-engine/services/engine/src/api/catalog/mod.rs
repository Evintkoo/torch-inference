// Copyright (c) 2026 Torviello.
//! Model catalog reads for ENG-004.
use axum::Json;
use axum::extract::{Extension, Path, State};

use crate::api::schemas::{Envelope, ModelDetail, ModelSummary, envelope};
use crate::api::{AppState, RequestContext};
use crate::error::{AppError, AppResult};

pub async fn list_models(
    State(state): State<AppState>,
    Extension(_context): Extension<RequestContext>,
) -> AppResult<Json<Envelope<Vec<ModelSummary>>>> {
    let registry = state.registry.snapshot();
    let mut data = Vec::with_capacity(registry.all().len());
    for record in registry.all() {
        data.push(summary(&state, record).await);
    }
    Ok(Json(envelope(
        data,
        "",
        "cpu",
        vec!["catalog_only".to_owned()],
    )))
}

pub async fn get_model(
    State(state): State<AppState>,
    Extension(_context): Extension<RequestContext>,
    Path(model_id): Path<String>,
) -> AppResult<Json<Envelope<ModelDetail>>> {
    crate::model::validate_model_id(&model_id)?;
    let registry = state.registry.snapshot();
    let record = registry.find(&model_id).ok_or(AppError::ModelNotFound)?;
    let detail = ModelDetail::from_record(record, summary(&state, record).await);
    Ok(Json(envelope(detail, &model_id, "cpu", Vec::new())))
}

pub(crate) async fn summary(state: &AppState, record: &crate::model::ModelRecord) -> ModelSummary {
    let locally_available = state.assets.is_ready(&record.id);
    let download_state = if locally_available {
        "ready"
    } else {
        state
            .acquisition
            .state(&record.id)
            .await
            .map_or("absent", |value| value.as_str())
    };
    let slot = state.models.slot_state(&record.id).ok();
    let load_state = slot.as_ref().map_or("unloaded", |slot| slot.state.as_str());
    let mut summary =
        ModelSummary::from_record(record, locally_available, download_state, load_state);
    summary.backend = slot.and_then(|slot| slot.backend);
    // An added model declares no size: it is that of the file it was given.
    if record.source_url.is_empty() {
        summary.size_bytes = state.assets.size_bytes(&record.id);
    }
    summary
}
