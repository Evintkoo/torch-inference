// Copyright (c) 2026 Torviello.
//! The real router built from the test configuration.

use axum::Router;
use torviello_engine::api::{build_state, router};

use crate::engine_config::config;

/// The real router built from [`config`].
pub fn app() -> Router {
    router(&build_state(config()).expect("state"))
}
