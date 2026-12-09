// Copyright (c) 2026 Torviello.
//! WebSocket client helpers beyond `ws_session`: a connect that may fail, and a
//! close that resets the connection instead of ending it politely.

use std::time::Duration;

use tokio_tungstenite::MaybeTlsStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

use crate::ws_session::{Engine, Socket, token};

/// [`ws_session::connect`] that reports a refused upgrade instead of panicking.
pub async fn try_connect(engine: &Engine, path: &str) -> Option<Socket> {
    let mut request = format!("ws://127.0.0.1:{}{path}", engine.port)
        .into_client_request()
        .expect("request");
    request.headers_mut().insert(
        "sec-websocket-protocol",
        "torviello.v1".parse().expect("header"),
    );
    request.headers_mut().insert(
        "authorization",
        format!("Bearer {}", token()).parse().expect("header"),
    );
    tokio_tungstenite::connect_async(request)
        .await
        .ok()
        .map(|(socket, _)| socket)
}

/// Make dropping `socket` send a TCP reset (zero linger), so the server's
/// next write to it fails at once instead of being accepted into a buffer.
#[allow(deprecated)]
pub fn reset_on_drop(socket: &mut Socket) {
    if let MaybeTlsStream::Plain(tcp) = socket.get_mut() {
        tcp.set_linger(Some(Duration::ZERO)).expect("linger");
    }
}
