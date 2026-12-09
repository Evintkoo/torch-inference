// Copyright (c) 2026 Torviello.
//! A copy of the bundled model registry and assets in a scratch directory,
//! with chosen registry lines rewritten, so a test can run the real engine
//! against a model whose metadata disagrees with what it really outputs.

use std::path::{Path, PathBuf};

use torviello_engine::config::Config;

/// The scratch directory; removed when dropped.
pub struct Variant {
    root: PathBuf,
}

impl Drop for Variant {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn copy_assets(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("model dir");
    for entry in std::fs::read_dir(from).expect("models") {
        let entry = entry.expect("entry");
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let target = to.join(&name);
        if entry.file_type().expect("type").is_dir() {
            copy_assets(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("copy");
        }
    }
}

/// Rewrite the line starting `key =` inside model `id`'s registry block.
fn rewrite(registry: &str, id: &str, key: &str, line: &str) -> String {
    let marker = format!("id = \"{id}\"");
    let mut in_block = false;
    let mut done = false;
    let out: Vec<String> = registry
        .lines()
        .map(|current| {
            if current.starts_with("[[models]]") {
                in_block = false;
            }
            if current == marker {
                in_block = true;
            }
            if in_block && current.starts_with(&format!("{key} = ")) {
                done = true;
                return line.to_owned();
            }
            current.to_owned()
        })
        .collect();
    assert!(done, "no `{key}` line in the registry block of {id}");
    out.join("\n") + "\n"
}

/// `config` pointed at a scratch registry and model root, where each edit
/// `(model id, key, replacement line)` has been applied to the bundled registry
/// and each `(model id, bytes)` asset replaces that model's bundled one (its
/// manifest and registry digest and size follow).
#[must_use]
pub fn variant_with_assets(
    mut config: Config,
    assets: &[(&str, &[u8])],
    edits: &[(&str, &str, &str)],
) -> (Variant, Config) {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = std::env::temp_dir().join(format!("torviello-variant-{}", uuid::Uuid::new_v4()));
    let guard = Variant { root: root.clone() };
    copy_assets(&manifest.join("../../models"), &root.join("models"));
    let mut registry = std::fs::read_to_string(manifest.join("../../config/model-registry.toml"))
        .expect("registry");
    for (id, bytes) in assets {
        let digest = torviello_engine::model::sha256_hex(bytes);
        let size = bytes.len();
        let dir = root.join("models").join(id);
        std::fs::write(dir.join("asset.bin"), bytes).expect("asset");
        std::fs::write(
            dir.join("manifest.json"),
            format!(
                r#"{{"model_id":"{id}","digest":"{digest}","size_bytes":{size},"activated_at":1}}"#
            ),
        )
        .expect("manifest");
        registry = rewrite(
            &registry,
            id,
            "content_hash",
            &format!("content_hash = \"{digest}\""),
        );
        registry = rewrite(&registry, id, "size_bytes", &format!("size_bytes = {size}"));
    }
    for (id, key, line) in edits {
        registry = rewrite(&registry, id, key, line);
    }
    std::fs::write(root.join("registry.toml"), registry).expect("write registry");
    config.model_registry = root.join("registry.toml").to_string_lossy().into_owned();
    config.model_root = root.join("models").to_string_lossy().into_owned();
    (guard, config)
}
