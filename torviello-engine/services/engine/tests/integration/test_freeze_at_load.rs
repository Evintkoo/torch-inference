// Copyright (c) 2026 Torviello.
//! T-CUST-5 (engine side), F3, T-LOG: `freeze_at_load` (ticket 0065, C5). With the
//! `freeze-shim` feature and the flag on, the loader freezes the registered plain
//! asset once into a cache file beside it and serves that; flag off nothing
//! changes; flag on without the feature is refused at startup with exit 2.
#[path = "../support/engine_config.rs"]
mod engine_config;

/// F3: the build has no shim, so a configuration asking for it never starts.
#[cfg(not(feature = "freeze-shim"))]
#[test]
fn f3_the_flag_without_the_shim_exits_2_with_a_config_rejection() {
    use std::process::{Command, Stdio};
    let config = std::fs::canonicalize("../../config/default.toml").expect("config");
    let dir = std::env::temp_dir().join(format!("torviello-freeze-exit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch");
    let run = |flag: &str| {
        Command::new(env!("CARGO_BIN_EXE_torviello-engine"))
            .env("TORCH_CONFIG", &config)
            .env("TORCH_MODEL_ROOT", &dir)
            .env(
                "TORCH_DATABASE_URL",
                format!("sqlite://{}/engine.db", dir.display()),
            )
            .env("TORCH_PORT", "0")
            .env("TORCH_FREEZE_AT_LOAD", flag)
            .env("TORCH_AUTH_JWT_SECRET", "0123456789abcdef0123456789abcdef")
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("engine runs")
    };
    let output = run("true").wait_with_output().expect("exits");
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stdout).contains("\"event\":\"config_rejected\""));
    let mut config = engine_config::config();
    config.freeze_at_load = true;
    assert!(config.validate().is_err(), "validate refuses the flag");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(feature = "freeze-shim")]
mod with_shim {
    use super::*;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    const MODEL: &str = "engine-demo-torchscript";
    use torviello_engine::api::{AppState, build_state};

    #[derive(Clone, Default)]
    struct Lines(Arc<Mutex<Vec<String>>>);

    impl std::io::Write for Lines {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            let mut lines = self.0.lock().expect("lines");
            lines.extend(String::from_utf8_lossy(buf).lines().map(str::to_owned));
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Lines {
        type Writer = Self;
        fn make_writer(&'a self) -> Self::Writer {
            self.clone()
        }
    }

    /// The log capture is process-wide, so tests that count events run one at a time.
    static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    fn lines() -> &'static Lines {
        static LINES: std::sync::OnceLock<Lines> = std::sync::OnceLock::new();
        LINES.get_or_init(|| {
            let lines = Lines::default();
            tracing::subscriber::set_global_default(
                tracing_subscriber::fmt()
                    .json()
                    .with_max_level(tracing::Level::DEBUG)
                    .with_writer(lines.clone())
                    .finish(),
            )
            .expect("one global subscriber per test binary");
            lines
        })
    }

    /// Count of `name` events that carry the `freeze_at_load` variant.
    fn events(name: &str) -> usize {
        lines()
            .0
            .lock()
            .expect("lines")
            .iter()
            .filter(|line| line.contains(&format!("\"event\":\"{name}\"")))
            .filter(|line| line.contains("freeze_at_load"))
            .count()
    }

    fn model_root(tag: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("torviello-freeze-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let target = root.join(MODEL);
        std::fs::create_dir_all(&target).expect("scratch");
        for entry in std::fs::read_dir(Path::new("../../models").join(MODEL)).expect("model") {
            let entry = entry.expect("entry");
            std::fs::copy(entry.path(), target.join(entry.file_name())).expect("copy");
        }
        root
    }

    fn cache_files(root: &Path) -> Vec<PathBuf> {
        std::fs::read_dir(root.join(MODEL))
            .expect("dir")
            .map(|e| e.expect("entry").path())
            .filter(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().contains(".freeze-"))
            })
            .collect()
    }

    async fn load(root: &Path, freeze: bool) -> AppState {
        lines();
        let mut config = engine_config::config();
        config.model_root = root.display().to_string();
        config.freeze_at_load = freeze;
        let state = build_state(config).expect("state");
        state.models.load(MODEL).await.expect("loads");
        state
    }

    fn forward(state: &AppState) -> Vec<f32> {
        let guard = state.models.acquire(MODEL).expect("guard");
        let image = torviello_engine::api::classify::prepared::prepare_images(
            &guard,
            &[axum::body::Bytes::from(png())],
        )
        .expect("prepare");
        torviello_engine::api::classify::prepared::infer_prepared(&guard, &image, 5)
            .expect("infer")
            .remove(0)
            .predictions
            .iter()
            .map(|p| p.score)
            .collect()
    }

    fn png() -> Vec<u8> {
        let mut out = Vec::new();
        let image = image::RgbImage::from_fn(40, 30, |x, y| {
            image::Rgb([
                u8::try_from(x * 6).unwrap_or(255),
                u8::try_from(y * 8).unwrap_or(255),
                90,
            ])
        });
        image::DynamicImage::ImageRgb8(image)
            .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
            .expect("png");
        out
    }

    #[tokio::test]
    async fn flag_on_freezes_once_logs_once_and_serves_the_same_answers() {
        let _turn = ONE_AT_A_TIME.lock().await;
        let root = model_root("on");
        let plain_root = model_root("plain");
        let plain = load(&plain_root, false).await;
        assert!(
            cache_files(&plain_root).is_empty(),
            "flag off writes nothing"
        );
        let before = events("asset_variant_selected");
        let state = load(&root, true).await;
        let cached = cache_files(&root);
        assert_eq!(cached.len(), 1, "{cached:?}");
        assert_eq!(events("asset_variant_selected"), before + 1);
        let (a, b) = (forward(&plain), forward(&state));
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(&b) {
            assert!((x - y).abs() <= 5e-5 * x.abs().max(1e-6), "{x} vs {y}");
        }
        // A second load reuses the cache file instead of freezing again.
        let stamp = std::fs::metadata(&cached[0])
            .expect("meta")
            .modified()
            .expect("mtime");
        let again = load(&root, true).await;
        assert_eq!(cache_files(&root), cached);
        assert_eq!(
            std::fs::metadata(&cached[0])
                .expect("meta")
                .modified()
                .expect("mtime"),
            stamp
        );
        assert_eq!(forward(&again), b);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&plain_root);
    }

    /// A model directory that cannot be written still loads: the cache goes to the temp dir.
    #[tokio::test]
    async fn a_read_only_model_directory_caches_in_the_temp_dir() {
        use std::os::unix::fs::PermissionsExt;
        let _turn = ONE_AT_A_TIME.lock().await;
        let root = model_root("readonly");
        let dir = root.join(MODEL);
        std::fs::set_permissions(&dir, PermissionsExt::from_mode(0o555)).expect("chmod");
        let before = events("asset_variant_selected");
        let state = load(&root, true).await;
        std::fs::set_permissions(&dir, PermissionsExt::from_mode(0o755)).expect("chmod");
        assert_eq!(
            events("asset_variant_selected"),
            before + 1,
            "frozen copy served"
        );
        assert!(
            cache_files(&root).is_empty(),
            "nothing written beside the asset"
        );
        assert_eq!(forward(&state).len(), 5);
        let _ = std::fs::remove_dir_all(&root);
    }
}
