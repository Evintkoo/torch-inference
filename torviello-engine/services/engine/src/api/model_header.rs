// Copyright (c) 2026 Torviello.
//! The header `x-model-id`: which model answered, or refused after it was found.
use std::sync::{Arc, OnceLock};

use axum::http::{HeaderMap, HeaderName, HeaderValue};

/// Shared by a request and the layer that writes its response headers.
#[derive(Clone, Debug, Default)]
pub struct ResolvedModel(Arc<OnceLock<String>>);

impl ResolvedModel {
    /// Name the model the request got hold of.
    pub fn set(&self, model_id: &str) {
        let _ = self.0.set(model_id.to_owned());
    }

    pub(super) fn stamp(&self, headers: &mut HeaderMap) {
        // Every character a model id may hold is valid in a header.
        if let Some(Ok(value)) = self.0.get().map(|id| HeaderValue::from_str(id)) {
            headers.insert(HeaderName::from_static("x-model-id"), value);
        }
    }
}
