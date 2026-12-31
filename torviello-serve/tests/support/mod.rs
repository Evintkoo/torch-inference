// Copyright (c) 2026 Torviello.
//! What the tests of the running program share. The engine they use is the real
//! one: `TORVIELLO_ENGINE_BIN`, else the debug build of `torviello-engine`.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::Value;
use torviello_serve::infrastructure::settings::Store;

pub const PATIENCE: Duration = Duration::from_secs(30);

/// A 3-label classifier of 16 by 16 pixels, taken from the engine's tests.
pub const TINY: &[u8] =
    include_bytes!("../../../torviello-engine/services/engine/tests/fixtures/tiny-conv-a.onnx");
pub const TINY_SHA256: &str = "82edf56f6fbc1f6bca77bb3b53601b529b25cba5c282cc37ee5bb46405ae73b9";

pub fn engine_program() -> PathBuf {
    let built = || {
        let name = format!("torviello-engine{}", std::env::consts::EXE_SUFFIX);
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../torviello-engine/target/debug")
            .join(name)
    };
    let program = std::env::var_os("TORVIELLO_ENGINE_BIN").map_or_else(built, PathBuf::from);
    assert!(
        program.is_file(),
        "no engine at {}: run `cargo build --locked -p torviello-engine --features onnx,turbojpeg` in torviello-engine",
        program.display()
    );
    program
}

/// A program in `folder` that runs `script`.
#[cfg(unix)]
pub fn program(folder: &Path, script: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = folder.join("not-the-engine");
    std::fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

/// `broken_engine.py` as a program: it dies when asked for `die_on`.
#[cfg(unix)]
pub fn broken_engine(folder: &Path, die_on: &str, marker: &Path) -> PathBuf {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/broken_engine.py");
    let script = format!(
        "exec python3 '{}' '{die_on}' '{}'",
        script.display(),
        marker.display()
    );
    program(folder, &script)
}

/// A data folder of its own, with the spaces and letters of T-PROC-5.
pub fn folder() -> (tempfile::TempDir, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("my data é").join("Torviello Serve");
    (root, data)
}

/// Settings that give the engine a body limit of 1 MiB.
pub fn kept(data: &Path) -> std::sync::Arc<Store> {
    std::fs::create_dir_all(data).unwrap();
    std::fs::write(data.join("settings.json"), r#"{"max_upload_mb": 1}"#).unwrap();
    std::sync::Arc::new(Store::open(data, 8421).0)
}

/// Puts the model `tiny` where the engine finds it at its start, ready to load.
pub fn add_tiny_model(data: &Path) {
    let models = data.join("models");
    std::fs::create_dir_all(models.join("tiny")).unwrap();
    std::fs::write(models.join("tiny/asset.bin"), TINY).unwrap();
    let digest = format!("sha256:{TINY_SHA256}");
    let manifest = serde_json::json!({"model_id": "tiny", "digest": digest, "size_bytes": TINY.len(), "activated_at": 0});
    std::fs::write(models.join("tiny/manifest.json"), manifest.to_string()).unwrap();
    let record = format!(
        "[[models]]\nid = \"tiny\"\nversion = \"1\"\ntask = \"classification\"\nformat = \"onnx\"\n\
         content_hash = \"{digest}\"\nsource_url = \"\"\nlabels = [\"one\", \"two\", \"three\"]\n\
         input_height = 16\ninput_width = 16\n"
    );
    std::fs::write(models.join("user-models.toml"), record).unwrap();
}

pub fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

pub fn command(data: &Path, port: u16) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_torviello-serve"));
    command.arg("--no-open").arg("--data-dir").arg(data);
    command.arg("--port").arg(port.to_string());
    command.env_remove("RUST_LOG").stdin(Stdio::null());
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    command
}

/// What `read` gives, or a panic when it takes too long.
pub fn first_line<T: Send + 'static>(read: impl FnOnce() -> T + Send + 'static) -> T {
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(read());
    });
    receive.recv_timeout(PATIENCE).expect("Serve said nothing")
}

/// A running Serve, killed without warning when dropped. Its engine then ends
/// by itself.
pub struct Serve {
    pub child: Child,
    pub port: u16,
    stdout: Option<BufReader<ChildStdout>>,
}

impl Drop for Serve {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn port_in(line: &str) -> u16 {
    let rest = line
        .split_once("http://127.0.0.1:")
        .unwrap_or_else(|| panic!("{line:?}"))
        .1;
    rest.split_once('/').unwrap().0.parse().unwrap()
}

impl Serve {
    /// With the real engine, once it answers.
    pub fn with_engine(data: &Path) -> Self {
        let mut command = command(data, free_port());
        command.arg("--engine").arg(engine_program());
        let serve = Self::spawn(command);
        serve.wait_for("running");
        serve
    }

    pub fn spawn(mut command: Command) -> Self {
        let mut child = command.spawn().unwrap();
        let mut stdout = BufReader::new(child.stdout.take().unwrap());
        // Made first, so that a start that says nothing is not left running.
        let mut serve = Self {
            child,
            port: 0,
            stdout: None,
        };
        let (line, stdout) = first_line(move || {
            let mut line = String::new();
            stdout.read_line(&mut line).unwrap();
            (line, stdout)
        });
        if line.is_empty() {
            let mut reason = String::new();
            serve
                .child
                .stderr
                .take()
                .unwrap()
                .read_to_string(&mut reason)
                .unwrap();
            panic!("Serve ended instead of starting: {reason}");
        }
        serve.port = port_in(&line);
        serve.stdout = Some(stdout);
        serve
    }

    pub fn fetch(&self, path: &str) -> Value {
        let answer = call(self.port, "GET", path, &[], b"");
        assert_eq!(answer.status, 200, "{path}: {}", answer.body);
        answer.json()
    }

    pub fn submit(&self, path: &str, kind: &str, body: &[u8]) -> Answer {
        let kind = format!("content-type: {kind}");
        call(self.port, "POST", path, &[&kind], body)
    }

    pub fn wait_for(&self, state: &str) -> Duration {
        let asked = Instant::now();
        loop {
            let status = self.fetch("/api/status");
            if status["engine"]["state"] == state {
                return asked.elapsed();
            }
            assert!(asked.elapsed() < PATIENCE, "not {state}: {status}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Classifies a small picture with the loaded `tiny`.
    pub fn classify_tiny(&self) -> Answer {
        self.submit(
            "/engine/classify",
            FORM,
            &classify_body("tiny", &png(16, 0)),
        )
    }

    pub fn load_tiny(&self) {
        let answer = call(self.port, "POST", "/engine/models/tiny/load", &[], b"");
        assert!(answer.status < 300, "{}: {}", answer.status, answer.body);
    }
}

pub struct Answer {
    pub status: u16,
    // Read only by tests that need a Unix program as the engine.
    #[cfg_attr(not(unix), allow(dead_code))]
    pub headers: Vec<String>,
    pub body: String,
}

impl Answer {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("{}", self.body))
    }
}

/// One request on its own connection.
pub fn call(port: u16, method: &str, path: &str, headers: &[&str], body: &[u8]) -> Answer {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_read_timeout(Some(PATIENCE)).unwrap();
    stream.set_write_timeout(Some(PATIENCE)).unwrap();
    let mut request = format!(
        "{method} {path} HTTP/1.1\r\nhost: 127.0.0.1:{port}\r\nconnection: close\r\ncontent-length: {}\r\n",
        body.len()
    );
    for header in headers {
        request.push_str(header);
        request.push_str("\r\n");
    }
    request.push_str("\r\n");
    stream.write_all(request.as_bytes()).unwrap();
    // A refused body may not be read to its end; the answer still arrives.
    let _ = stream.write_all(body);
    let mut reply = Vec::new();
    let read = stream.read_to_end(&mut reply);
    let reply = String::from_utf8_lossy(&reply).into_owned();
    let (head, body) = reply
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("{method} {path}: {read:?} {reply:?}"));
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
        body: body.to_owned(),
    }
}

/// The `Content-Type` of [`classify_body`].
pub const FORM: &str = "multipart/form-data; boundary=next-part";

/// A call of `classify` or `detect` for one picture.
pub fn classify_body(model: &str, picture: &[u8]) -> Vec<u8> {
    let mut body = format!(
        "--next-part\r\ncontent-disposition: form-data; name=\"model_id\"\r\n\r\n{model}\r\n\
         --next-part\r\ncontent-disposition: form-data; name=\"images\"; filename=\"a.png\"\r\n\
         content-type: image/png\r\n\r\n"
    )
    .into_bytes();
    body.extend(picture);
    body.extend(b"\r\n--next-part--\r\n");
    body
}

fn chunk(png: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    png.extend(u32::try_from(data.len()).unwrap().to_be_bytes());
    let from = png.len();
    png.extend(kind);
    png.extend(data);
    let mut crc = u32::MAX;
    for byte in &png[from..] {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    png.extend((!crc).to_be_bytes());
}

/// A black RGB picture, `side` pixels square, made `padding` bytes larger by a
/// part that readers skip.
pub fn png(side: u16, padding: usize) -> Vec<u8> {
    let rows = vec![0_u8; usize::from(side) * (usize::from(side) * 3 + 1)];
    // zlib with stored blocks, and its checksum of zeros.
    let mut zlib = vec![0x78, 0x01];
    let blocks: Vec<_> = rows.chunks(0xFFFF).collect();
    for (i, block) in blocks.iter().enumerate() {
        let length = u16::try_from(block.len()).unwrap();
        zlib.push(u8::from(i + 1 == blocks.len()));
        zlib.extend(length.to_le_bytes());
        zlib.extend((!length).to_le_bytes());
        zlib.extend(*block);
    }
    let sum = u32::try_from(rows.len() % 65_521).unwrap();
    zlib.extend(((sum << 16) | 1).to_be_bytes());
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = Vec::new();
    header.extend(u32::from(side).to_be_bytes());
    header.extend(u32::from(side).to_be_bytes());
    header.extend([8, 2, 0, 0, 0]);
    chunk(&mut png, *b"IHDR", &header);
    if padding > 0 {
        chunk(&mut png, *b"prVt", &vec![7; padding]);
    }
    chunk(&mut png, *b"IDAT", &zlib);
    chunk(&mut png, *b"IEND", &[]);
    png
}
