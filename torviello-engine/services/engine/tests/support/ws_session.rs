// Copyright (c) 2026 Torviello.
//! A real engine process plus a real `torviello.v1` WebSocket client.

use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

pub const SECRET: &str = "websocket-test-secret-0123456789-abcdefgh";
pub const MAX_FRAME: usize = 65_536;

pub struct Engine {
    child: Child,
    pub port: u16,
    root: PathBuf,
}

impl Drop for Engine {
    fn drop(&mut self) {
        crate::process::stop(&mut self.child);
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

pub fn models_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../models")
}

pub fn registry() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../config/model-registry.toml")
}

pub fn token() -> String {
    let claims =
        json!({"sub": "ws-test", "roles": ["operator", "inference"], "exp": 4_102_444_800_u64});
    jsonwebtoken::encode(
        &jsonwebtoken::Header::default(),
        &claims,
        &jsonwebtoken::EncodingKey::from_secret(SECRET.as_bytes()),
    )
    .expect("token")
}

pub async fn start_with_env(limit: usize, ping_ms: Option<u64>, env: &[(&str, &str)]) -> Engine {
    let port = TcpListener::bind("127.0.0.1:0")
        .expect("port")
        .local_addr()
        .expect("addr")
        .port();
    let root = std::env::temp_dir().join(format!("torviello-ws-{port}"));
    std::fs::create_dir_all(&root).expect("dir");
    let mut command = Command::new(env!("CARGO_BIN_EXE_torviello-engine"));
    if let Some(millis) = ping_ms {
        command.env("TORCH_WS_PING_INTERVAL_MS", millis.to_string());
    }
    command.envs(env.iter().copied());
    let child = command
        .env("TORCH_PORT", port.to_string())
        .env("TORCH_AUTH_JWT_SECRET", SECRET)
        .env("TORCH_MODEL_ROOT", models_root())
        .env("TORCH_MODEL_REGISTRY", registry())
        .env("TORCH_MAX_FRAME_BYTES", MAX_FRAME.to_string())
        .env("INFERENCE_MAX_QUEUE_DEPTH", limit.to_string())
        .env(
            "TORCH_DATABASE_URL",
            format!("sqlite://{}/e.db", root.display()),
        )
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn");
    let engine = Engine { child, port, root };
    for _ in 0..100 {
        if reqwest::get(format!("http://127.0.0.1:{port}/health/live"))
            .await
            .is_ok()
        {
            return engine;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("engine did not start");
}

pub async fn load(engine: &Engine, model: &str) {
    let response = reqwest::Client::new()
        .post(format!(
            "http://127.0.0.1:{}/models/{model}/load",
            engine.port
        ))
        .bearer_auth(token())
        .send()
        .await
        .expect("load");
    assert_eq!(response.status(), 202, "{model}");
}

pub type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

pub async fn connect(engine: &Engine, path: &str) -> Socket {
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
    let (socket, response) = tokio_tungstenite::connect_async(request)
        .await
        .expect("upgrade");
    assert_eq!(response.headers()["sec-websocket-protocol"], "torviello.v1");
    socket
}

pub async fn send(socket: &mut Socket, value: &Value) {
    socket
        .send(Message::Text(value.to_string().into()))
        .await
        .expect("send");
}

pub async fn next_json(socket: &mut Socket) -> Value {
    loop {
        match tokio::time::timeout(Duration::from_secs(10), socket.next())
            .await
            .expect("timely frame")
        {
            Some(Ok(Message::Text(text))) => {
                return serde_json::from_str(text.as_str()).expect("json");
            }
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
            other => panic!("expected a text frame, got {other:?}"),
        }
    }
}

pub fn png(color: [u8; 3]) -> Vec<u8> {
    let image = image::RgbImage::from_pixel(64, 64, image::Rgb(color));
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("png");
    bytes.into_inner()
}
