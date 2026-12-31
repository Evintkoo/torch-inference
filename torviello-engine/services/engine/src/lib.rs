// Copyright (c) 2026 Torviello.
//! Torviello Engine runtime. Implements ENG-001 through ENG-026.
//! Delivery traceability: ED-001, ED-004, ED-012, and ED-020.

pub mod acquisition;
pub mod admin;
pub mod api;
pub mod asset;
pub mod audio;
pub mod auth;
pub mod config;
pub mod domain;
pub mod entry;
pub mod error;
pub mod model;
pub mod observability;
#[cfg(feature = "persistence")]
pub mod persistence;
pub mod registration;
pub mod resilience;
pub mod runtime;
pub mod security;
pub mod server;
#[cfg(feature = "telemetry")]
pub mod telemetry;

pub use error::{AppError, AppResult, ErrorEnvelope};

/// Build the HTTP surface. Every registered path is declared in
/// `torviello-engine/contracts/openapi.yaml`.
pub fn router(state: &api::AppState) -> axum::Router {
    api::router(state)
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    #[tokio::test]
    async fn the_public_router_serves_the_same_routes_as_the_api_router() {
        let root = std::env::temp_dir().join(format!("torviello-lib-{}", uuid::Uuid::new_v4()));
        let mut config =
            crate::config::Config::from_path(std::path::Path::new("../../config/default.toml"))
                .expect("default config");
        config.model_registry = "../../config/model-registry.toml".to_owned();
        config.model_root = root.display().to_string();
        let state = crate::api::build_state(config).expect("state");
        for (path, expected) in [
            ("/health/live", StatusCode::OK),
            ("/no/such/route", StatusCode::UNAUTHORIZED),
        ] {
            let response = super::router(&state)
                .oneshot(Request::get(path).body(Body::empty()).expect("request"))
                .await
                .expect("response");
            assert_eq!(response.status(), expected, "{path}");
        }
        let _ = std::fs::remove_dir_all(root);
    }
}
