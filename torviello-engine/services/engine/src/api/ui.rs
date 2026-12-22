// Copyright (c) 2026 Torviello.
//! The built-in web UI (WEB-UI-001 to WEB-UI-008): static files embedded in
//! the binary. The shell is public like `/docs`; the API it calls is not.
use axum::http::header::{
    CONTENT_SECURITY_POLICY, CONTENT_TYPE, REFERRER_POLICY, X_CONTENT_TYPE_OPTIONS,
};
use axum::response::IntoResponse;

const POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; \
img-src 'self'; media-src blob:; connect-src 'self'; base-uri 'none'; \
form-action 'none'; frame-ancestors 'none'";

fn file(content_type: &'static str, body: &'static str) -> impl IntoResponse {
    (
        [
            (CONTENT_TYPE, content_type),
            (CONTENT_SECURITY_POLICY, POLICY),
            (X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (REFERRER_POLICY, "no-referrer"),
        ],
        body,
    )
}

pub async fn index() -> impl IntoResponse {
    file(
        "text/html; charset=utf-8",
        include_str!("../../assets/ui/index.html"),
    )
}

pub async fn app_js() -> impl IntoResponse {
    file(
        "text/javascript; charset=utf-8",
        include_str!("../../assets/ui/app.js"),
    )
}

pub async fn tasks_js() -> impl IntoResponse {
    file(
        "text/javascript; charset=utf-8",
        include_str!("../../assets/ui/tasks.js"),
    )
}

pub async fn app_css() -> impl IntoResponse {
    file(
        "text/css; charset=utf-8",
        include_str!("../../assets/ui/app.css"),
    )
}

pub async fn logo() -> impl IntoResponse {
    file("image/svg+xml", include_str!("../../assets/ui/logo.svg"))
}
