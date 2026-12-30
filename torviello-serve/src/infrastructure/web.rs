// Copyright (c) 2026 Torviello.
//! The page. `build.rs` puts its files into the program, so only files that were
//! built can be asked for.

use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};

/// One built file, named by its path below the page's folder.
pub struct Asset {
    pub path: &'static str,
    pub bytes: &'static [u8],
}

pub static EMBEDDED: &[Asset] = include!(concat!(env!("OUT_DIR"), "/page.rs"));

/// The file at a request path, if the page has it.
pub(super) fn file(page: &'static [Asset], path: &str) -> Option<Response> {
    let name = match path.strip_prefix('/')? {
        "" => "index.html",
        name => name,
    };
    let asset = page.iter().find(|asset| asset.path == name)?;
    // The build puts a hash of the content into every name below `assets/`.
    let cache = if name.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    let headers = [
        (header::CONTENT_TYPE, content_type(name)),
        (header::CACHE_CONTROL, cache),
    ];
    Some((StatusCode::OK, headers, asset.bytes).into_response())
}

/// With `nosniff` a browser runs a script only under its own type.
fn content_type(name: &str) -> &'static str {
    match name.rsplit_once('.').map_or("", |(_, ending)| ending) {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" => "image/jpeg",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}
