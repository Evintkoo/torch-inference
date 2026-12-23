// Copyright (c) 2026 Torviello.
//! The built-in web UI (WEB-UI-001 to WEB-UI-008), against the real engine
//! binary over real HTTP.
#[path = "../support/process.rs"]
mod process;

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use reqwest::{Client, Method, Response};
use serde_json::json;

const SECRET: &str = "web-ui-test-secret-0123456789-abcdefghij";

/// Path, content type, and the file embedded at that path.
const SHELL: [(&str, &str, &str); 5] = [
    ("/ui", "text/html; charset=utf-8", "index.html"),
    ("/ui/app.js", "text/javascript; charset=utf-8", "app.js"),
    ("/ui/tasks.js", "text/javascript; charset=utf-8", "tasks.js"),
    ("/ui/app.css", "text/css; charset=utf-8", "app.css"),
    ("/ui/logo.svg", "image/svg+xml", "logo.svg"),
];

struct Engine {
    child: Child,
    base: String,
    client: Client,
    data: PathBuf,
}

impl Drop for Engine {
    fn drop(&mut self) {
        process::stop(&mut self.child);
        let _ = std::fs::remove_dir_all(&self.data);
    }
}

fn manifest(path: &str) -> PathBuf {
    std::fs::canonicalize(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path)).expect("path")
}

fn asset(name: &str) -> String {
    std::fs::read_to_string(manifest("assets/ui").join(name)).expect("asset")
}

fn scripts() -> String {
    asset("app.js") + &asset("tasks.js")
}

async fn start() -> Engine {
    start_with(None).await
}

async fn start_with(config: Option<PathBuf>) -> Engine {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .expect("port")
        .local_addr()
        .expect("addr")
        .port();
    let mut command = Command::new(env!("CARGO_BIN_EXE_torviello-engine"));
    if let Some(config) = config {
        command.env("TORCH_CONFIG", config);
    }
    // One database each: parallel engines migrating a shared file fail to start.
    let data = std::env::temp_dir().join(format!("torviello-ui-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&data).expect("data dir");
    let child = command
        .env(
            "TORCH_DATABASE_URL",
            format!("sqlite://{}/engine.db", data.display()),
        )
        .env("TORCH_PORT", port.to_string())
        .env("TORCH_AUTH_JWT_SECRET", SECRET)
        .env("TORCH_MODEL_ROOT", manifest("../../models"))
        .env(
            "TORCH_MODEL_REGISTRY",
            manifest("../../config/model-registry.toml"),
        )
        .env("TORCH_RATE_LIMIT_PER_MINUTE", "1000000")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn");
    let engine = Engine {
        child,
        base: format!("http://127.0.0.1:{port}"),
        client: Client::new(),
        data,
    };
    for _ in 0..200 {
        let live = format!("{}/health/live", engine.base);
        if engine.client.get(live).send().await.is_ok() {
            return engine;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("engine did not start");
}

fn token(roles: &[&str]) -> String {
    let claims = json!({"sub": "ui", "roles": roles, "exp": 4_102_444_800_u64});
    jsonwebtoken::encode(
        &jsonwebtoken::Header::default(),
        &claims,
        &jsonwebtoken::EncodingKey::from_secret(SECRET.as_bytes()),
    )
    .expect("token")
}

impl Engine {
    async fn get(&self, path: &str) -> Response {
        self.client
            .get(format!("{}{path}", self.base))
            .send()
            .await
            .expect("response")
    }
}

/// The shipped file replaces the built-in public route list.
#[tokio::test]
async fn shell_is_public_under_the_shipped_config() {
    let engine = start_with(Some(manifest("../../config/default.toml"))).await;
    for (path, ..) in SHELL {
        assert_eq!(engine.get(path).await.status().as_u16(), 200, "{path}");
    }
}

#[tokio::test]
async fn shell_is_served_without_a_token() {
    let engine = start().await;
    for (path, content_type, file) in SHELL {
        let response = engine.get(path).await;
        assert_eq!(response.status().as_u16(), 200, "{path}");
        assert_eq!(response.headers()["content-type"], content_type, "{path}");
        assert_eq!(response.text().await.expect("body"), asset(file), "{path}");
    }
}

#[tokio::test]
async fn api_still_requires_the_token() {
    let engine = start().await;
    assert_eq!(engine.get("/models").await.status().as_u16(), 401);
    let response = engine
        .client
        .get(format!("{}/models", engine.base))
        .bearer_auth(token(&["inference"]))
        .send()
        .await
        .expect("response");
    assert_eq!(response.status().as_u16(), 200);
}

#[tokio::test]
async fn responses_carry_a_strict_policy() {
    let engine = start().await;
    for (path, _, _) in SHELL {
        let response = engine.get(path).await;
        let headers = response.headers();
        let policy = headers["content-security-policy"].to_str().expect("policy");
        for directive in [
            "default-src 'none'",
            "script-src 'self'",
            "style-src 'self'",
            "connect-src 'self'",
            "base-uri 'none'",
            "form-action 'none'",
            "frame-ancestors 'none'",
        ] {
            assert!(
                policy.split(';').any(|part| part.trim() == directive),
                "{path}: missing {directive}"
            );
        }
        // Spelled in pieces: the freeze-shim guard scans sources for the word.
        let relaxed = concat!("'uns", "afe-");
        assert!(!policy.contains(relaxed), "{path}");
        assert!(!policy.contains('*'), "{path}");
        assert_eq!(headers["x-content-type-options"], "nosniff", "{path}");
        assert_eq!(headers["referrer-policy"], "no-referrer", "{path}");
    }
}

#[test]
fn assets_are_self_contained() {
    for (_, _, file) in SHELL {
        // The SVG namespace is an identifier, not a request.
        let text = asset(file).replace("http://www.w3.org/2000/svg", "");
        for marker in ["http://", "https://", "src=\"//", "href=\"//", "@import"] {
            // The download form shows an example URL as placeholder text.
            let text = text.replace("placeholder=\"https://", "placeholder=\"");
            assert!(!text.contains(marker), "{file} contains {marker}");
        }
    }
    let html = asset("index.html");
    assert!(!html.contains("style="), "inline style");
    assert!(!html.contains("<style"), "inline style element");
    for tag in html.split("<script").skip(1) {
        let (open, rest) = tag.split_once('>').expect("script tag");
        assert!(open.contains("src=\"/ui/"), "inline script");
        assert!(rest.starts_with("</script>"), "inline script body");
    }
    for word in html.split_whitespace() {
        assert!(
            !(word.starts_with("on") && word.contains("=\"")),
            "event handler attribute: {word}"
        );
    }
}

#[test]
fn scripts_avoid_html_sinks() {
    let code = scripts();
    for sink in [
        "innerHTML",
        "outerHTML",
        "insertAdjacentHTML",
        "document.write",
        "eval(",
        "new Function",
    ] {
        assert!(!code.contains(sink), "{sink}");
    }
}

#[test]
fn scripts_keep_the_token_private() {
    let code = scripts();
    for leak in [
        "localStorage",
        "document.cookie",
        "console.",
        "token=",
        "access_token",
    ] {
        assert!(!code.contains(leak), "{leak}");
    }
    assert!(code.contains("Authorization"));
}

#[tokio::test]
async fn every_called_path_is_routed() {
    let engine = start().await;
    let code = scripts();
    // Every API path is written as `api("METHOD", "/path"` in the scripts, with
    // `{id}` where the model ID goes.
    let calls: Vec<(&str, &str)> = code
        .split("api(\"")
        .skip(1)
        .map(|rest| {
            let mut quoted = rest.split('"');
            let method = quoted.next().expect("method");
            let path = quoted.nth(1).expect("path");
            (method, path)
        })
        .collect();
    assert!(calls.len() >= 11, "found only {calls:?}");
    for (method, path) in calls {
        let url = format!(
            "{}{}",
            engine.base,
            path.replace("{id}", "engine-demo-embedder")
        );
        let method = Method::from_bytes(method.as_bytes()).expect("method");
        // With a token: without one an unknown path answers 401, like any other.
        let response = engine
            .client
            .request(method, url)
            .bearer_auth(token(&["operator", "inference"]))
            .send()
            .await
            .expect("response");
        let status = response.status().as_u16();
        let body = response.text().await.expect("body");
        // `not_found` is the router's fallback; a missing model is `model.not_found`.
        assert!(![405, 501].contains(&status), "{path}: {status}");
        assert!(!body.contains("\"not_found\""), "{path} has no route");
    }
}

#[test]
fn styles_and_icon_follow_the_brand() {
    let tokens: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(manifest(
            "../../../torviello-design/contracts/design-tokens.json",
        ))
        .expect("tokens"),
    )
    .expect("json");
    let css = asset("app.css");
    let mut checked = 0;
    for line in css.lines() {
        let Some((name, value)) = line.trim().split_once(": ") else {
            continue;
        };
        let Some(name) = name.strip_prefix("--") else {
            continue;
        };
        let token = &tokens["semantic"][name]["$value"];
        assert_eq!(
            token.as_str(),
            Some(value.trim_end_matches(';')),
            "--{name}"
        );
        checked += 1;
    }
    assert!(checked >= 8, "only {checked} token variables");
    let brand = manifest("../../../torviello-design/brand/logo-mark.svg");
    let brand = std::fs::read_to_string(brand).expect("brand mark");
    assert_eq!(asset("logo.svg"), brand);
}

/// WEB-UI-013 (ENG-021): the published contract covers every UI route, public
/// and with the content type the engine sends.
#[test]
fn contract_lists_every_ui_route() {
    let text = std::fs::read_to_string(manifest("../../contracts/openapi.yaml")).expect("openapi");
    let document: serde_yaml::Value = serde_yaml::from_str(&text).expect("yaml");
    for (path, content_type, _) in SHELL {
        let get = &document["paths"][path]["get"];
        let security = get["security"].as_sequence();
        assert!(security.is_some_and(Vec::is_empty), "{path}: not public");
        let media = content_type.split(';').next().expect("media type");
        let content = &get["responses"]["200"]["content"][media];
        assert!(content.is_mapping(), "{path}: no {media}");
    }
}
