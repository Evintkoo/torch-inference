// Copyright (c) 2026 Torviello.
//! What a registration or deletion refuses, and that a refusal changes nothing.
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::{Value, json};
use tower::ServiceExt;

use super::test_support::{Engine, config_in, imported, linear, send};
use crate::api::{build_state, router};
use crate::auth::LocalKey;
use crate::runtime::test_support::{LINEAR_BODY, capture};

const BYTES: &[u8] = LINEAR_BODY.as_bytes();

fn with(key: &str, value: Value) -> Value {
    let mut request = linear("mine", BYTES);
    request[key] = value;
    request
}

async fn refused(engine: &Engine, request: Value, reason: &str) {
    let (status, body) = engine.register(request).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["code"], "invalid_input");
    let detail = body["detail"].as_str().expect("detail");
    assert!(detail.contains(reason), "{detail}");
}

fn untouched(engine: &Engine) {
    assert!(!engine.root().join("user-models.toml").exists());
    assert!(!engine.root().join("mine").exists());
    assert_eq!(engine.state.registry.snapshot().all().len(), 1);
}

#[tokio::test]
async fn a_bad_descriptor_is_refused_with_its_reason() {
    let engine = Engine::new("refuse-descriptor");
    let filter = "resize_filter must be \"triangle\" or \"bicubic\"";
    for (request, reason) in [
        (with("task", json!("painting")), "task must be one of"),
        (with("format", json!("gguf")), "format must be one of"),
        (
            with("asset_digest", json!({"algorithm": "sha512", "value": "0"})),
            "asset_digest.algorithm",
        ),
        (
            with("asset_digest", json!({"algorithm": "sha256", "value": "0"})),
            "content_hash must be",
        ),
        (with("resize_filter", json!("nearest")), filter),
        (
            with("resample", json!("lanczos")),
            "resample must be \"pillow\"",
        ),
        (
            with("detector_output", json!("boxes")),
            "detector_output must be \"rows\" or \"detr\"",
        ),
        (with("detector_output", json!("rows")), "unless task is"),
        (with("resize_shorter", json!(8)), "resize_shorter must be 0"),
        (with("image_mean", json!([0.5])), "given together"),
        (with("input_width", json!(0)), "input_width must be"),
        (with("input_height", json!(5000)), "input_height must be"),
        (with("input_channels", json!(9)), "input_channels must be"),
        (with("sample_rate", json!(1)), "sample_rate must be"),
        (with("labels", json!(["a", "a"])), "labels must not repeat"),
        (with("labels", json!([""])), "none empty"),
        (with("version", json!("")), "version must not be empty"),
        (with("model_id", json!("../up")), "id must be"),
        (with("model_id", json!("Import")), "keeps for itself"),
        (
            with("model_id", json!("user-models.toml")),
            "keeps for itself",
        ),
        (with("image_men", json!([0.5])), "unknown field `image_men`"),
        (json!({"model_id": "mine"}), "missing field `task`"),
    ] {
        refused(&engine, request, reason).await;
    }
    let (status, body) = engine.register(linear("Shipped", BYTES)).await;
    assert_eq!(status, StatusCode::CONFLICT, "one folder: {body}");
    untouched(&engine);
    engine.clean();
}

#[tokio::test]
async fn a_bad_import_is_refused_and_the_file_stays() {
    let engine = Engine::new("refuse-import");
    for name in ["", ".hidden", "..", "a/b", "a\\b"] {
        refused(&engine, imported("mine", BYTES, name), "plain file name").await;
    }
    refused(&engine, imported("mine", BYTES, "gone.bin"), "not a file").await;
    std::fs::create_dir(engine.root().join("import/folder")).expect("folder");
    refused(&engine, imported("mine", BYTES, "folder"), "not a file").await;
    engine.offer("other.bin", b"other bytes");
    refused(
        &engine,
        imported("mine", BYTES, "other.bin"),
        "does not match",
    )
    .await;
    assert!(engine.root().join("import/other.bin").is_file());

    #[cfg(unix)]
    {
        std::fs::write(engine.dir.join("outside.bin"), BYTES).expect("outside");
        let link = engine.root().join("import/link.bin");
        std::os::unix::fs::symlink(engine.dir.join("outside.bin"), link).expect("link");
        let (status, body) = engine.register(imported("mine", BYTES, "link.bin")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["code"], "model.path_outside_root", "{body}");
    }
    let mut config = config_in(&engine.dir);
    config.max_model_bytes = 4;
    let app = router(&build_state(config).expect("state"));
    engine.offer("big.bin", BYTES);
    let request = imported("mine", BYTES, "big.bin");
    let (status, body) = send(&app, "POST", "/api/v1/models", Some(request)).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE, "{body}");
    assert!(engine.root().join("import/big.bin").is_file());
    untouched(&engine);
    engine.clean();
}

#[tokio::test]
async fn a_failed_save_leaves_the_model_and_the_import_file_as_they_were() {
    let engine = Engine::new("refuse-save");
    let blocker = engine.root().join("user-models.toml.tmp");
    std::fs::create_dir(&blocker).expect("blocker");
    engine.offer("mine.bin", BYTES);
    let (status, body) = engine.register(imported("mine", BYTES, "mine.bin")).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{body}");
    assert!(engine.root().join("import/mine.bin").is_file());
    let (status, _) = engine.register(linear("mine", BYTES)).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    untouched(&engine);

    std::fs::remove_dir(&blocker).expect("unblock");
    engine.register(imported("mine", BYTES, "mine.bin")).await;
    std::fs::create_dir(&blocker).expect("blocker");
    let (status, _) = engine.delete("mine").await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(engine.root().join("mine/asset.bin").is_file());
    assert_eq!(engine.load("mine").await.0, StatusCode::ACCEPTED);
    engine.clean();
}

#[cfg(unix)]
#[tokio::test]
async fn files_that_cannot_be_written_or_removed_are_reported() {
    use std::os::unix::fs::PermissionsExt;
    let engine = Engine::new("refuse-files");
    let folder = engine.root().join("mine");
    let lock = |mode| {
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(mode)).expect("mode");
    };
    engine.offer("mine.bin", BYTES);
    engine.register(imported("mine", BYTES, "mine.bin")).await;

    // Removal: the entry goes first, so the leftovers belong to no model.
    lock(0o500);
    let (status, body) = engine.delete("mine").await;
    lock(0o700);
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{body}");
    assert_eq!(engine.delete("mine").await.0, StatusCode::NOT_FOUND);

    // They are replaced by the next registration.
    engine.offer("mine.bin", BYTES);
    let (status, body) = engine.register(imported("mine", BYTES, "mine.bin")).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(engine.load("mine").await.0, StatusCode::ACCEPTED);

    // Writing: an import into a folder that takes no new file puts the file back.
    std::fs::remove_file(engine.root().join("user-models.toml")).expect("forget");
    let engine = engine.restart();
    let request = linear("shipped", BYTES);
    let shipped = engine.root().join("shipped");
    std::fs::create_dir_all(shipped.join("manifest.json.tmp")).expect("blocker");
    engine.offer("s.bin", BYTES);
    let mut request = request;
    request["import_file"] = json!("s.bin");
    let (status, body) = engine.register(request).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{body}");
    assert!(engine.root().join("import/s.bin").is_file());
    assert!(!shipped.join("asset.bin").exists());
    assert!(!shipped.join("manifest.json").exists());
    engine.clean();
}

#[tokio::test]
async fn the_other_answers_of_the_two_routes() {
    let engine = Engine::new("refuse-routes");
    let (status, body) = engine.delete("unknown").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["code"], "model.not_found");
    let (status, body) = engine.delete(".hidden").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "model.invalid_name");

    let large = with("display_name", json!("x".repeat(70_000)));
    for (kind, body, expected) in [
        ("text/plain", "{}".to_owned(), 415),
        ("application/json", "{".to_owned(), 400),
        ("application/json", large.to_string(), 413),
    ] {
        let request = Request::post("/api/v1/models")
            .header("content-type", kind)
            .body(Body::from(body))
            .expect("request");
        let response = engine.app.clone().oneshot(request).await.expect("response");
        assert_eq!(response.status().as_u16(), expected, "{kind}");
    }
    let (status, _) = engine.send("GET", "/api/v1/models", None).await;
    assert_eq!(status, StatusCode::OK);
    engine.clean();
}

#[test]
fn only_an_admin_changes_the_registry_and_a_refusal_is_logged() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let secret = "a-test-secret-of-at-least-32-bytes";
    let engine = runtime.block_on(async { Engine::new("refuse-role") });
    let mut config = config_in(&engine.dir);
    config.auth_enabled = true;
    let mut state = build_state(config).expect("state");
    state.local_key = LocalKey::from_secret(secret).map(Arc::new);
    let app = router(&state);
    let ask = |method: &str, uri: &str, role: &str| {
        let claims = json!({"sub": "user-1", "roles": [role], "exp": 4_000_000_000_u64});
        let key = EncodingKey::from_secret(secret.as_bytes());
        let token = encode(&Header::default(), &claims, &key).expect("token");
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(Body::from(linear("mine", BYTES).to_string()))
            .expect("request");
        runtime
            .block_on(app.clone().oneshot(request))
            .expect("response")
    };
    let (register, delete) = ("/api/v1/models", "/api/v1/models/shipped");
    let (statuses, events) = capture(|| {
        [
            ask("POST", register, "operator"),
            ask("DELETE", delete, "operator"),
        ]
        .map(|response| response.status())
    });
    assert_eq!(statuses, [StatusCode::FORBIDDEN; 2]);
    let denied: Vec<_> = events
        .iter()
        .filter(|line| line["fields"]["event"] == "model.registration_denied")
        .collect();
    assert_eq!(denied.len(), 1, "{events:?}");
    assert_eq!(denied[0]["fields"]["actor"], "user-1");
    assert_eq!(denied[0]["fields"]["error_code"], "forbidden");
    assert_eq!(ask("POST", register, "admin").status(), StatusCode::CREATED);
    assert_eq!(
        ask("DELETE", delete, "admin").status(),
        StatusCode::NO_CONTENT
    );
    engine.clean();
}

#[cfg(unix)]
#[tokio::test]
async fn a_planted_link_never_replaces_the_offered_file() {
    let engine = Engine::new("refuse-planted");
    let folder = engine.root().join("shipped");
    std::fs::create_dir(&folder).expect("folder");
    std::os::unix::fs::symlink(engine.dir.join("elsewhere"), folder.join("asset.bin"))
        .expect("link");
    engine.offer("s.bin", BYTES);
    let request = imported("shipped", BYTES, "s.bin");
    let (status, body) = engine.register(request).await;
    assert_eq!(body["code"], "model.path_outside_root", "{status} {body}");
    let offered = engine.root().join("import/s.bin");
    assert!(offered.symlink_metadata().expect("still there").is_file());
    assert_eq!(std::fs::read(offered).expect("read"), BYTES);
    engine.clean();
}

#[tokio::test]
async fn a_public_read_never_opens_the_changes_that_share_its_path() {
    let engine = Engine::new("refuse-public");
    for default_public in [false, true] {
        let mut config = config_in(&engine.dir);
        config.auth_enabled = true;
        config.access_control.default_public = default_public;
        for path in ["/api/v1/models", "/api/v1/models/{modelId}", "/system/logs"] {
            config.access_control.public_routes.push(path.to_owned());
        }
        let app = router(&build_state(config).expect("state"));
        let (status, _) = send(&app, "GET", "/api/v1/models", None).await;
        assert_eq!(status, StatusCode::OK, "the read is public");
        for (method, uri) in [
            ("POST", "/api/v1/models"),
            ("DELETE", "/api/v1/models/shipped"),
            ("DELETE", "/system/logs"),
        ] {
            let body = Some(linear("mine", BYTES));
            let (status, body) = send(&app, method, uri, body).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri} {body}");
        }
    }
    untouched(&engine);
    engine.clean();
}

#[test]
fn the_events_name_the_model_and_never_a_file() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let engine = runtime.block_on(async { Engine::new("refuse-log") });
    engine.offer("secret-name.bin", BYTES);
    let ((), events) = capture(|| {
        runtime.block_on(async {
            engine
                .register(imported("mine", b"x", "secret-name.bin"))
                .await;
            engine
                .register(imported("mine", BYTES, "secret-name.bin"))
                .await;
            engine.delete("mine").await;
        });
    });
    let named = |event: &str| {
        events
            .iter()
            .find(|line| line["fields"]["event"] == event)
            .map_or_else(|| panic!("{event} {events:?}"), |line| &line["fields"])
    };
    let denied = named("model.registration_denied");
    assert_eq!(denied["error_code"], "invalid_input");
    assert_eq!(denied["model_id"], "mine");
    assert_eq!(denied["actor"], "local");
    let registered = named("model.registered");
    assert_eq!(registered["model_id"], "mine");
    let digest = registered["descriptor_digest"].as_str().expect("digest");
    assert!(digest.starts_with("sha256:"));
    assert_eq!(named("model_deleted")["model_id"], "mine");
    let log = events.iter().map(ToString::to_string).collect::<String>();
    assert!(!log.contains("secret-name"), "{log}");
    assert!(!log.contains(&engine.dir.display().to_string()), "{log}");
    engine.clean();
}

/// A mounted model folder may take no new files. Only an import needs one.
#[cfg(unix)]
#[tokio::test]
async fn an_engine_starts_on_a_model_folder_that_takes_no_new_folder() {
    use std::os::unix::fs::PermissionsExt;
    let engine = Engine::new("refuse-read-only");
    let (dir, root) = (engine.dir.clone(), engine.root());
    drop(engine);
    let _ = std::fs::remove_dir(root.join("import"));
    let mode = |mode| std::fs::set_permissions(&root, std::fs::Permissions::from_mode(mode));
    mode(0o555).expect("read only");
    let (state, events) = capture(|| build_state(config_in(&dir)));
    mode(0o755).expect("writable");
    state.expect("starts");
    let warned: Vec<_> = events
        .iter()
        .filter(|line| line["fields"]["event"] == "import_folder_unavailable")
        .collect();
    assert_eq!(warned.len(), 1, "{events:?}");
    assert_eq!(warned[0]["level"], "WARN");
    let logged = warned[0].to_string();
    assert!(!logged.contains(&root.display().to_string()), "{logged}");
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_preflight_is_answered_without_running_the_route() {
    let engine = Engine::new("refuse-preflight");
    let request = Request::builder()
        .method("OPTIONS")
        .uri("/api/v1/models")
        .header("origin", "https://console.example")
        .header("access-control-request-method", "POST")
        .body(Body::empty())
        .expect("request");
    let response = engine.app.clone().oneshot(request).await.expect("response");
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let allowed = &response.headers()["access-control-allow-origin"];
    assert_eq!(allowed, "https://console.example");
    // Another origin gets the same empty answer and no leave.
    let request = Request::builder()
        .method("OPTIONS")
        .uri("/api/v1/models")
        .header("origin", "https://elsewhere.example")
        .header("access-control-request-method", "POST")
        .body(Body::empty())
        .expect("request");
    let response = engine.app.clone().oneshot(request).await.expect("response");
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert!(
        !response
            .headers()
            .contains_key("access-control-allow-origin")
    );
    engine.clean();
}

/// Who added and removed what, and who was refused, on one thread so that the
/// log of the request is caught.
#[test]
fn the_log_names_who_added_removed_or_was_refused() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let engine = Engine::new("refuse-logged");
    engine.offer("m.bin", BYTES);
    let ((), events) = capture(|| {
        runtime.block_on(async {
            let unfinished = json!({"model_id": "m"});
            assert_eq!(engine.register(unfinished).await.0, StatusCode::BAD_REQUEST);
            let request = imported("m", BYTES, "m.bin");
            assert_eq!(engine.register(request).await.0, StatusCode::CREATED);
            assert_eq!(engine.delete("m").await.0, StatusCode::NO_CONTENT);
        });
    });
    for name in [
        "model.registration_denied",
        "model.registered",
        "model_deleted",
    ] {
        let line = events
            .iter()
            .find(|line| line["fields"]["event"] == name)
            .unwrap_or_else(|| panic!("{name}: {events:?}"));
        assert!(line["fields"]["actor"].is_string(), "{line}");
    }
    engine.clean();
}
