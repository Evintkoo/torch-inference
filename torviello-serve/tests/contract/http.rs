// Copyright (c) 2026 Torviello.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use torviello_serve::application::engine_process::{EngineProcess, Settings};
use torviello_serve::domain::catalog::Catalog;
use torviello_serve::domain::health::HealthRule;
use torviello_serve::domain::history::History;
use torviello_serve::infrastructure::http::{App, api_paths, listen, router};
use torviello_serve::infrastructure::import::Imports;
use torviello_serve::infrastructure::inventory::Inventory;
use torviello_serve::infrastructure::log::Log;
use torviello_serve::infrastructure::proxy;
use torviello_serve::infrastructure::web::Asset;

static PAGE: &[Asset] = &[
    Asset {
        path: "assets/app-0a1b2c3d.js",
        bytes: b"js",
    },
    Asset {
        path: "assets/face.woff2",
        bytes: b"font",
    },
    Asset {
        path: "index.html",
        bytes: b"<!doctype html>page",
    },
];

fn free_port() -> u16 {
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    free.local_addr().unwrap().port()
}

struct Server {
    port: u16,
    log: tempfile::TempDir,
}

impl Server {
    /// Binds as the program does, from a free port upwards.
    async fn start() -> Self {
        let listener = listen(free_port()).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let folder = tempfile::tempdir().unwrap();
        let log = Arc::new(Log::open(folder.path(), 1_000_000, false).unwrap());
        let history = Arc::new(History::default());
        let kept = crate::support::kept(folder.path());
        let app = App {
            port,
            port_given: false,
            port_taken: None,
            page: PAGE,
            started_at: 1_234,
            log: Arc::clone(&log),
            engine: EngineProcess::start(Settings {
                program: folder.path().join("no-engine"),
                data: folder.path().to_path_buf(),
                kept: Arc::clone(&kept),
                debug: false,
                start_limit: Duration::from_secs(1),
                health: HealthRule::default(),
                registry: "models = []".into(),
                log,
                history: Arc::clone(&history),
            })
            .unwrap(),
            history,
            client: proxy::client(),
            catalog: Catalog::load().unwrap(),
            inventory: Inventory::new(Arc::clone(&kept)),
            kept,
            imports: Imports::new(folder.path().to_path_buf(), 1, Duration::from_secs(1)),
        };
        tokio::spawn(async move { axum::serve(listener, router(Arc::new(app))).await.unwrap() });
        Self { port, log: folder }
    }

    fn own(&self) -> String {
        format!("Host: 127.0.0.1:{}", self.port)
    }

    async fn send(&self, line: &str, headers: &[&str]) -> Answer {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).await.unwrap();
        let mut request = format!("{line}\r\n");
        for header in headers {
            request.push_str(header);
            request.push_str("\r\n");
        }
        request.push_str("Connection: close\r\nContent-Length: 0\r\n\r\n");
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).await.unwrap();
        let (head, body) = reply.split_once("\r\n\r\n").expect("a complete answer");
        let mut lines = head.lines();
        let status = lines
            .next()
            .unwrap()
            .split(' ')
            .nth(1)
            .unwrap()
            .parse()
            .unwrap();
        let headers = lines.map(str::to_ascii_lowercase).collect();
        Answer {
            status,
            headers,
            body: body.to_string(),
        }
    }
}

struct Answer {
    status: u16,
    headers: Vec<String>,
    body: String,
}

impl Answer {
    fn header(&self, name: &str) -> Option<&str> {
        let prefix = format!("{name}: ");
        self.headers
            .iter()
            .find_map(|header| header.strip_prefix(&prefix))
    }

    fn assert_guarded(&self) {
        let policy = "default-src 'self'; img-src 'self' blob:; frame-ancestors 'none'";
        assert_eq!(self.header("content-security-policy"), Some(policy));
        assert_eq!(self.header("x-content-type-options"), Some("nosniff"));
        assert!(
            !self
                .headers
                .iter()
                .any(|h| h.starts_with("access-control-")),
            "{:?}",
            self.headers
        );
    }
}

const METHODS: [&str; 7] = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"];
/// The page, every route of Serve's own, every call it passes to the engine,
/// and addresses it has nothing at.
fn paths() -> Vec<&'static str> {
    let mut paths = vec![
        "/",
        "/assets/app-0a1b2c3d.js",
        "/api/models",
        "/engine/classify",
        "/engine/detect",
        "/engine/models/x/download",
        "/engine/models/x/load",
        "/engine/models/x/unload",
        "/engine/api/v1/models/x",
        "/nothing",
    ];
    paths.extend(api_paths());
    paths
}

/// The foreign-page rule knows a call by its first segment: a route of Serve's
/// own under another one would be guarded as a file of the page.
#[test]
fn every_route_of_serve_is_under_api() {
    for path in api_paths() {
        assert!(path.starts_with("/api/"), "{path}");
    }
}

#[tokio::test]
async fn a_wrong_host_is_refused_on_every_route_and_method() {
    let server = Server::start().await;
    for method in METHODS {
        for path in paths() {
            let line = format!("{method} {path} HTTP/1.1");
            let answer = server.send(&line, &["Host: evil.test"]).await;
            assert_eq!(answer.status, 403, "{line}");
            answer.assert_guarded();
        }
    }
}

#[tokio::test]
async fn a_foreign_origin_is_refused_on_every_route_and_method() {
    let server = Server::start().await;
    let own = server.own();
    for method in METHODS {
        for path in paths() {
            for origin in ["Origin: http://evil.test", "Origin: null"] {
                let line = format!("{method} {path} HTTP/1.1");
                let answer = server.send(&line, &[&own, origin]).await;
                assert_eq!(answer.status, 403, "{line} {origin}");
                answer.assert_guarded();
            }
        }
    }
}

/// What a browser says of a link that is followed.
const LINK: [&str; 2] = ["Sec-Fetch-Mode: navigate", "Sec-Fetch-Dest: document"];

/// A browser does not send `Origin` with every request of a page, but says in
/// `Sec-Fetch-Site` where it came from. Only a link may bring another page here.
#[tokio::test]
async fn what_another_page_asks_for_is_refused_on_every_route_and_method() {
    let server = Server::start().await;
    let own = server.own();
    for method in METHODS {
        for path in paths() {
            let line = format!("{method} {path} HTTP/1.1");
            let call = path.starts_with("/api/") || path.starts_with("/engine/");
            for site in ["cross-site", "same-site", "elsewhere"] {
                let site = format!("Sec-Fetch-Site: {site}");
                let answer = server.send(&line, &[&own, &site]).await;
                assert_eq!(answer.status, 403, "{line} {site}");
                answer.assert_guarded();
                let answer = server.send(&line, &[&own, &site, LINK[0], LINK[1]]).await;
                let followed = method == "GET" && !call;
                assert_eq!(answer.status != 403, followed, "{line} {site} link");
            }
            for site in ["same-origin", "none"] {
                let site = format!("Sec-Fetch-Site: {site}");
                let answer = server.send(&line, &[&own, &site]).await;
                assert_ne!(answer.status, 403, "{line} {site}");
            }
        }
    }
}

#[tokio::test]
async fn a_repeated_fetch_header_is_refused_and_a_body_is_not_waited_for() {
    let server = Server::start().await;
    let own = server.own();
    let line = "GET / HTTP/1.1";
    let own_page = "Sec-Fetch-Site: same-origin";
    for name in ["Sec-Fetch-Site", "Sec-Fetch-Mode", "Sec-Fetch-Dest"] {
        let header = format!("{name}: same-origin");
        let answer = server.send(line, &[&own, &header, &header]).await;
        assert_eq!(answer.status, 403, "{name}");
    }
    assert_eq!(server.send(line, &[&own, own_page]).await.status, 200);
    // Answered at once: nothing of the body this announces is ever sent.
    let mut stream = TcpStream::connect(("127.0.0.1", server.port))
        .await
        .unwrap();
    let request = format!(
        "POST /api/models/import HTTP/1.1\r\n{own}\r\nSec-Fetch-Site: cross-site\r\n\
         Content-Length: 1000000\r\n\r\n"
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut first = [0_u8; 12];
    let read = tokio::time::timeout(Duration::from_secs(5), stream.read_exact(&mut first));
    read.await.expect("an answer without the body").unwrap();
    assert_eq!(&first, b"HTTP/1.1 403");
    let log = std::fs::read_to_string(server.log.path().join("serve.log")).unwrap();
    assert!(log.contains(r#""reason":"origin""#), "{log}");
}

#[tokio::test]
async fn doubled_missing_and_unreadable_headers_are_refused() {
    let server = Server::start().await;
    let own = server.own();
    let good = format!("Origin: http://127.0.0.1:{}", server.port);
    let line = "GET / HTTP/1.1";
    let cases: [&[&str]; 5] = [
        &[],
        &[&own, "Host: evil.test"],
        &["Host: evil.test", &own],
        &[&own, &good, "Origin: http://evil.test"],
        &[&own, "Origin: http://127.0.0.1:é"],
    ];
    for headers in cases {
        assert_eq!(server.send(line, headers).await.status, 403, "{headers:?}");
    }
    // An absolute request target names its own host, whatever `Host` says.
    let absolute = "GET http://evil.test/api/status HTTP/1.1";
    assert_eq!(server.send(absolute, &[&own]).await.status, 403);
    assert_eq!(server.send(line, &[&own, &good]).await.status, 200);
}

#[tokio::test]
async fn a_refusal_is_a_problem_document_and_is_logged() {
    let server = Server::start().await;
    let answer = server.send("GET / HTTP/1.1", &["Host: evil.test"]).await;
    assert_eq!(
        answer.header("content-type"),
        Some("application/problem+json")
    );
    let problem: Value = serde_json::from_str(&answer.body).unwrap();
    assert_eq!(problem["status"], 403);
    assert_eq!(problem["code"], "forbidden");
    assert!(problem["title"].is_string() && problem["detail"].is_string());
    let log = std::fs::read_to_string(server.log.path().join("serve.log")).unwrap();
    assert!(log.contains(r#""event":"request_refused""#) && log.contains(r#""reason":"host""#));
    assert!(
        !log.contains("evil.test"),
        "what a stranger sent must not be logged"
    );
}

/// Serve's half of T-SEC-3. That the client's `Authorization` never reaches the
/// engine is proved where the engine is called.
#[tokio::test]
async fn no_answer_carries_a_cors_header_or_repeats_a_credential() {
    let server = Server::start().await;
    let own = server.own();
    let origin = format!("Origin: http://localhost:{}", server.port);
    for method in METHODS {
        for path in paths() {
            let line = format!("{method} {path} HTTP/1.1");
            let headers = [
                own.as_str(),
                &origin,
                "Authorization: Bearer client-secret",
                "Access-Control-Request-Method: POST",
            ];
            let answer = server.send(&line, &headers).await;
            answer.assert_guarded();
            assert!(!answer.body.contains("client-secret"), "{line}");
            assert!(
                !answer.headers.iter().any(|h| h.contains("client-secret")),
                "{line}"
            );
        }
    }
    let log = std::fs::read_to_string(server.log.path().join("serve.log")).unwrap_or_default();
    assert!(!log.contains("client-secret"));
}

#[tokio::test]
async fn the_page_and_its_files_are_served_with_their_types_and_cache_rules() {
    let server = Server::start().await;
    let own = server.own();
    let forever = "public, max-age=31536000, immutable";
    for (path, kind, cache, body) in [
        (
            "/",
            "text/html; charset=utf-8",
            "no-cache",
            "<!doctype html>page",
        ),
        (
            "/index.html",
            "text/html; charset=utf-8",
            "no-cache",
            "<!doctype html>page",
        ),
        (
            "/assets/app-0a1b2c3d.js",
            "text/javascript; charset=utf-8",
            forever,
            "js",
        ),
        ("/assets/face.woff2", "font/woff2", forever, "font"),
    ] {
        let answer = server.send(&format!("GET {path} HTTP/1.1"), &[&own]).await;
        assert_eq!(answer.status, 200, "{path}");
        assert_eq!(answer.header("content-type"), Some(kind), "{path}");
        assert_eq!(answer.header("cache-control"), Some(cache), "{path}");
        assert_eq!(answer.body, body);
        answer.assert_guarded();
    }
    let head = server.send("HEAD / HTTP/1.1", &[&own]).await;
    assert_eq!((head.status, head.body.as_str()), (200, ""));
}

#[tokio::test]
async fn nothing_outside_the_page_can_be_read() {
    let server = Server::start().await;
    let own = server.own();
    for path in [
        "/nothing",
        "/assets",
        "/assets/",
        "/../Cargo.toml",
        "/%2e%2e/Cargo.toml",
        "//",
    ] {
        let answer = server.send(&format!("GET {path} HTTP/1.1"), &[&own]).await;
        assert_eq!(answer.status, 404, "{path}");
        assert_eq!(
            answer.header("content-type"),
            Some("application/problem+json")
        );
    }
    assert_eq!(server.send("POST / HTTP/1.1", &[&own]).await.status, 405);
}

#[tokio::test]
async fn a_refused_request_with_a_credential_leaves_no_trace_of_it() {
    let server = Server::start().await;
    let headers = ["Host: evil.test", "Authorization: Bearer client-secret"];
    let answer = server.send("GET /api/status HTTP/1.1", &headers).await;
    assert_eq!(answer.status, 403);
    assert!(!answer.body.contains("client-secret"));
    assert!(!answer.headers.iter().any(|h| h.contains("client-secret")));
    let log = std::fs::read_to_string(server.log.path().join("serve.log")).unwrap();
    assert!(log.contains(r#""event":"request_refused""#), "{log}");
    assert!(!log.contains("client-secret"), "{log}");
}

#[tokio::test]
async fn a_method_a_route_does_not_take_is_a_problem_document() {
    let server = Server::start().await;
    let own = server.own();
    for line in ["POST /api/status HTTP/1.1", "DELETE / HTTP/1.1"] {
        let answer = server.send(line, &[&own]).await;
        assert_eq!(answer.status, 405, "{line}");
        assert_eq!(
            answer.header("content-type"),
            Some("application/problem+json"),
            "{line}"
        );
        let problem: Value = serde_json::from_str(&answer.body).unwrap();
        assert_eq!(problem["code"], "method_not_allowed", "{line}");
        answer.assert_guarded();
    }
}

/// With `SO_REUSEADDR` macOS lets the loopback address be bound beside a
/// program that holds the port on every address.
#[tokio::test]
async fn a_port_held_on_every_address_counts_as_taken() {
    let holder = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
    let held = holder.local_addr().unwrap().port();
    let listener = listen(held).await.unwrap();
    assert_ne!(listener.local_addr().unwrap().port(), held);
}

#[tokio::test]
async fn a_port_just_left_is_used_again() {
    let listener = listen(free_port()).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut client = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let (accepted, _) = listener.accept().await.unwrap();
    // Closed by the server first, which leaves the port in TIME_WAIT.
    drop(accepted);
    assert_eq!(client.read(&mut [0; 1]).await.unwrap(), 0);
    drop(client);
    drop(listener);
    let again = listen(port).await.unwrap();
    assert_eq!(again.local_addr().unwrap().port(), port);
}

#[tokio::test]
async fn status_says_that_no_engine_runs() {
    let server = Server::start().await;
    let answer = server
        .send("GET /api/status HTTP/1.1", &[&server.own()])
        .await;
    assert_eq!(answer.status, 200);
    assert_eq!(answer.header("cache-control"), Some("no-cache"));
    let status: Value = serde_json::from_str(&answer.body).unwrap();
    let reason = status["engine"]["reason"].clone();
    assert!(reason.is_string());
    let expected = json!({
        "serve_version": env!("CARGO_PKG_VERSION"),
        "port": server.port,
        "serve_started_at": 1_234,
        "engine": {
            "state": "stopped", "version": null, "device": null,
            "memory_bytes": null, "started_at": null, "reason": reason,
        },
    });
    assert_eq!(status, expected);
}

#[tokio::test]
async fn serve_listens_on_the_loopback_address_only() {
    let listener = listen(free_port()).await.unwrap();
    assert_eq!(
        listener.local_addr().unwrap().ip(),
        std::net::Ipv4Addr::LOCALHOST
    );
}
