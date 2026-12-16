// Copyright (c) 2026 Torviello.
//! Confined, digest-verified model asset store for ENG-005.
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{AppError, AppResult};
use crate::model::validate_model_id;

pub mod variant;
pub use variant::VariantAsset;

pub const STAGING_DIR: &str = ".staging";
pub const ASSET_FILE: &str = "asset.bin";
pub const MANIFEST_FILE: &str = "manifest.json";
const COPY_BUFFER_BYTES: usize = 65_536;
/// A manifest modified more recently than this is never cached: a same-length
/// rewrite within the file system's timestamp granularity could keep its stamp.
const CACHE_MIN_AGE: Duration = Duration::from_secs(2);
const MAX_TASK_ID_BYTES: usize = 64;
/// How long a checked catalog entry is served without a stat call (owner decision D3,
/// ticket 0078): an out-of-band change is seen at most this late.
pub const CATALOG_REVALIDATE: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Manifest {
    pub model_id: String,
    pub digest: String,
    pub size_bytes: u64,
    pub activated_at: u64,
    /// Sibling asset files of the same model, by variant name (ticket 0065, C1).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub variants: BTreeMap<String, VariantAsset>,
}

/// What a cached manifest was read under. Two metadata calls rebuild it; any
/// difference sends the lookup back to the file.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stamp {
    asset_len: u64,
    manifest_len: u64,
    manifest_mtime: SystemTime,
    #[cfg(unix)]
    manifest_ino: u64,
    #[cfg(unix)]
    manifest_ctime: (i64, i64),
}

impl Stamp {
    /// `None` unless the asset is a regular file and the manifest exists.
    fn of(directory: &Path) -> Option<Self> {
        let asset = fs::symlink_metadata(directory.join(ASSET_FILE)).ok()?;
        if !asset.is_file() {
            return None;
        }
        let manifest = fs::metadata(directory.join(MANIFEST_FILE)).ok()?;
        Some(Self {
            asset_len: asset.len(),
            manifest_len: manifest.len(),
            manifest_mtime: manifest.modified().ok()?,
            #[cfg(unix)]
            manifest_ino: std::os::unix::fs::MetadataExt::ino(&manifest),
            #[cfg(unix)]
            manifest_ctime: (
                std::os::unix::fs::MetadataExt::ctime(&manifest),
                std::os::unix::fs::MetadataExt::ctime_nsec(&manifest),
            ),
        })
    }

    fn settled(&self) -> bool {
        self.manifest_mtime
            .elapsed()
            .is_ok_and(|age| age >= CACHE_MIN_AGE)
    }
}

#[derive(Debug, Clone)]
struct Cached {
    stamp: Stamp,
    manifest: Manifest,
    checked: Instant,
}

/// What a load digest was computed under: any write to the file moves the ctime,
/// which a process without root cannot set back (owner decision D2, ticket 0078).
#[derive(Debug, Clone, PartialEq, Eq)]
struct AssetStamp {
    len: u64,
    mtime: SystemTime,
    #[cfg(unix)]
    ino: u64,
    #[cfg(unix)]
    ctime: (i64, i64),
}

impl AssetStamp {
    fn of(path: &Path) -> Option<Self> {
        let metadata = fs::metadata(path).ok()?;
        Some(Self {
            len: metadata.len(),
            mtime: metadata.modified().ok()?,
            #[cfg(unix)]
            ino: std::os::unix::fs::MetadataExt::ino(&metadata),
            #[cfg(unix)]
            ctime: (
                std::os::unix::fs::MetadataExt::ctime(&metadata),
                std::os::unix::fs::MetadataExt::ctime_nsec(&metadata),
            ),
        })
    }

    fn settled(&self) -> bool {
        self.mtime.elapsed().is_ok_and(|age| age >= CACHE_MIN_AGE)
    }
}

/// Load digests by asset path: the stamp they were computed under, the digest, the byte count.
type LoadDigests = HashMap<PathBuf, (AssetStamp, String, u64)>;

#[derive(Debug, Clone)]
pub struct AssetStore {
    root: PathBuf,
    max_bytes: u64,
    /// Validated manifests by model id, shared by clones. Every lookup checks
    /// the stamp, so an out-of-band edit is seen on the next request.
    cache: Arc<RwLock<HashMap<String, Cached>>>,
    /// A cached entry checked less than this long ago is served without a stat call.
    revalidate: Duration,
    /// Load digests by asset path, with the stamp they were computed under.
    digests: Arc<RwLock<LoadDigests>>,
    /// Uncached manifest reads (a real counter for the cache tests).
    #[cfg(test)]
    reads: Arc<std::sync::atomic::AtomicUsize>,
    /// Stamp checks of cached entries.
    #[cfg(test)]
    stats: Arc<std::sync::atomic::AtomicUsize>,
    /// Load digests actually computed.
    #[cfg(test)]
    hashes: Arc<std::sync::atomic::AtomicUsize>,
}

impl AssetStore {
    pub fn new(root: &Path, max_bytes: u64) -> AppResult<Self> {
        fs::create_dir_all(root).map_err(|_| AppError::Unavailable)?;
        let root = fs::canonicalize(root).map_err(|_| AppError::Unavailable)?;
        let staging = root.join(STAGING_DIR);
        fs::create_dir_all(&staging).map_err(|_| AppError::Unavailable)?;
        if is_symlink(&staging)? {
            return Err(AppError::PathOutsideRoot);
        }
        Ok(Self {
            root,
            max_bytes,
            cache: Arc::default(),
            revalidate: CATALOG_REVALIDATE,
            digests: Arc::default(),
            #[cfg(test)]
            reads: Arc::default(),
            #[cfg(test)]
            stats: Arc::default(),
            #[cfg(test)]
            hashes: Arc::default(),
        })
    }

    /// The catalog revalidation window; zero checks the stamp on every lookup.
    #[must_use]
    pub fn with_revalidation(mut self, window: Duration) -> Self {
        self.revalidate = window;
        self
    }

    /// The digest of an asset about to be loaded. With `reuse`, a digest computed
    /// earlier is returned while the file's length, mtime, inode and ctime are
    /// unchanged and the file is older than two seconds; otherwise it is hashed.
    ///
    /// # Errors
    /// As [`digest_asset`].
    pub fn digest_for_load(
        &self,
        path: &Path,
        model_id: &str,
        reuse: bool,
    ) -> AppResult<(String, u64)> {
        let stamp = if reuse {
            AssetStamp::of(path).filter(AssetStamp::settled)
        } else {
            None
        };
        if let Some(stamp) = &stamp
            && let Ok(digests) = self.digests.read()
            && let Some((_, digest, bytes)) = digests.get(path).filter(|hit| &hit.0 == stamp)
        {
            tracing::debug!(
                event = "asset_digest_reused",
                model_id,
                bytes = *bytes,
                phase = "load"
            );
            return Ok((digest.clone(), *bytes));
        }
        #[cfg(test)]
        self.hashes
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let (digest, bytes) = digest_asset(path, model_id, "load")?;
        // Stamp taken before hashing: a write during the hash leaves a stale stamp, never a stale digest.
        if let Some(stamp) = stamp
            && let Ok(mut digests) = self.digests.write()
        {
            digests.insert(path.to_path_buf(), (stamp, digest.clone(), bytes));
        }
        Ok((digest, bytes))
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    #[must_use]
    pub fn max_bytes(&self) -> u64 {
        self.max_bytes
    }

    pub fn validate_local_source(&self, relative: &str) -> AppResult<()> {
        let relative_path = relative_path(relative)?;
        reject_symlink_components(&self.root, relative_path)?;
        let source = self.root.join(relative_path);
        let metadata = fs::metadata(&source).map_err(|_| AppError::InvalidSource)?;
        if !metadata.is_file() {
            return Err(AppError::InvalidSource);
        }
        if metadata.len() > self.max_bytes {
            return Err(AppError::ModelTooLarge);
        }
        Ok(())
    }

    pub fn model_dir(&self, model_id: &str) -> AppResult<PathBuf> {
        validate_model_id(model_id)?;
        let directory = self.root.join(model_id);
        ensure_child(&self.root, &directory)?;
        Ok(directory)
    }

    /// The validated manifest of a ready model. Served from the cache while the
    /// asset length and the manifest's length, mtime, inode and ctime are
    /// unchanged; otherwise read, parsed and validated as before.
    #[must_use]
    pub fn manifest(&self, model_id: &str) -> Option<Manifest> {
        let directory = self.model_dir(model_id).ok()?;
        if let Ok(cache) = self.cache.read()
            && let Some(hit) = cache.get(model_id)
            && hit.checked.elapsed() < self.revalidate
        {
            return Some(hit.manifest.clone());
        }
        #[cfg(test)]
        self.stats.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let Some(stamp) = Stamp::of(&directory) else {
            self.forget(model_id);
            return None;
        };
        if let Ok(mut cache) = self.cache.write()
            && let Some(hit) = cache.get_mut(model_id).filter(|hit| hit.stamp == stamp)
        {
            hit.checked = Instant::now();
            return Some(hit.manifest.clone());
        }
        let manifest = Self::read_manifest(&directory, model_id);
        #[cfg(test)]
        self.reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        match &manifest {
            Some(found) if stamp.settled() => {
                if let Ok(mut cache) = self.cache.write() {
                    cache.insert(
                        model_id.to_owned(),
                        Cached {
                            stamp,
                            manifest: found.clone(),
                            checked: Instant::now(),
                        },
                    );
                }
            }
            _ => self.forget(model_id),
        }
        manifest
    }

    fn forget(&self, model_id: &str) {
        if let Ok(mut cache) = self.cache.write() {
            cache.remove(model_id);
        }
    }

    fn read_manifest(directory: &Path, model_id: &str) -> Option<Manifest> {
        let text = fs::read_to_string(directory.join(MANIFEST_FILE)).ok()?;
        let manifest: Manifest = serde_json::from_str(&text).ok()?;
        if manifest.model_id != model_id || !valid_digest(&manifest.digest) {
            return None;
        }
        let asset = directory.join(ASSET_FILE);
        let metadata = fs::symlink_metadata(&asset).ok()?;
        if !metadata.is_file() || metadata.len() != manifest.size_bytes {
            return None;
        }
        Some(manifest)
    }

    #[must_use]
    pub fn is_ready(&self, model_id: &str) -> bool {
        self.manifest(model_id).is_some()
    }

    #[must_use]
    pub fn size_bytes(&self, model_id: &str) -> u64 {
        self.manifest(model_id).map_or(0, |item| item.size_bytes)
    }

    pub fn ready_asset(&self, model_id: &str) -> AppResult<(PathBuf, Manifest)> {
        let manifest = self.manifest(model_id).ok_or(AppError::ModelNotReady)?;
        let asset = self.model_dir(model_id)?.join(ASSET_FILE);
        let canonical = fs::canonicalize(&asset).map_err(|_| AppError::ModelNotReady)?;
        ensure_contained(&self.root, &canonical, &asset)?;
        Ok((canonical, manifest))
    }

    pub fn copy_local_to_staging(&self, relative: &str, task_id: &str) -> AppResult<PathBuf> {
        let relative_path = relative_path(relative)?;
        reject_symlink_components(&self.root, relative_path)?;
        let source = self.root.join(relative_path);
        let metadata = fs::metadata(&source).map_err(|_| AppError::InvalidSource)?;
        if !metadata.is_file() {
            return Err(AppError::InvalidSource);
        }
        if metadata.len() > self.max_bytes {
            return Err(AppError::ModelTooLarge);
        }
        let staging = self.staging_path(task_id)?;
        let mut reader = File::open(&source).map_err(|_| AppError::InvalidSource)?;
        write_bounded(&mut reader, &staging, self.max_bytes)?;
        Ok(staging)
    }

    pub fn commit(
        &self,
        staging: &Path,
        model_id: &str,
        expected_digest: &str,
    ) -> AppResult<Manifest> {
        let result = self.commit_inner(staging, model_id, expected_digest);
        if result.is_err() {
            let _ = fs::remove_file(staging);
        }
        result
    }

    fn commit_inner(
        &self,
        staging: &Path,
        model_id: &str,
        expected_digest: &str,
    ) -> AppResult<Manifest> {
        if !staging.starts_with(&self.root) {
            return Err(AppError::PathOutsideRoot);
        }
        let (digest, size_bytes) = digest_asset(staging, model_id, "commit")?;
        if size_bytes > self.max_bytes {
            return Err(AppError::ModelTooLarge);
        }
        if digest != expected_digest {
            return Err(AppError::DigestMismatch);
        }
        let directory = self.model_dir(model_id)?;
        fs::create_dir_all(&directory).map_err(|_| AppError::Internal)?;
        let asset = directory.join(ASSET_FILE);
        if is_symlink(&asset)? {
            return Err(AppError::PathOutsideRoot);
        }
        let temporary = directory.join("asset.bin.tmp");
        let _ = fs::remove_file(&temporary);
        fs::rename(staging, &temporary).map_err(|_| AppError::Internal)?;
        replace_file(&temporary, &asset)?;
        let manifest = Manifest {
            model_id: model_id.to_owned(),
            digest,
            size_bytes,
            activated_at: unix_seconds(),
            variants: BTreeMap::new(),
        };
        let manifest_tmp = directory.join("manifest.json.tmp");
        let payload = serde_json::to_vec(&manifest).map_err(|_| AppError::Internal)?;
        fs::write(&manifest_tmp, payload).map_err(|_| AppError::Internal)?;
        replace_file(&manifest_tmp, &directory.join(MANIFEST_FILE))?;
        self.forget(model_id);
        Ok(manifest)
    }

    pub fn staging_path(&self, task_id: &str) -> AppResult<PathBuf> {
        let valid = !task_id.is_empty()
            && task_id.len() <= MAX_TASK_ID_BYTES
            && task_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
        if !valid {
            return Err(AppError::Internal);
        }
        Ok(self.root.join(STAGING_DIR).join(format!("{task_id}.part")))
    }
}

fn relative_path(relative: &str) -> AppResult<&Path> {
    let path = Path::new(relative);
    if path.is_absolute()
        || path.as_os_str().is_empty()
        || path
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(AppError::PathOutsideRoot);
    }
    Ok(path)
}

/// Defence in depth for [`AssetStore::model_dir`]: `directory` must be a
/// direct, non-symlink child of `root`. A validated model id always passes;
/// this still refuses if that validation is ever weakened.
fn ensure_child(root: &Path, directory: &Path) -> AppResult<()> {
    if directory.parent() != Some(root) || is_symlink(directory)? {
        return Err(AppError::PathOutsideRoot);
    }
    Ok(())
}

/// Defence in depth for [`AssetStore::ready_asset`]: the resolved asset must
/// lie under `root` and the asset path itself must not be a symlink (one can
/// appear between the manifest check and this one).
fn ensure_contained(root: &Path, canonical: &Path, asset: &Path) -> AppResult<()> {
    if !canonical.starts_with(root) || is_symlink(asset)? {
        return Err(AppError::PathOutsideRoot);
    }
    Ok(())
}

fn is_symlink(path: &Path) -> AppResult<bool> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(metadata.file_type().is_symlink()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(AppError::PathOutsideRoot),
    }
}

fn reject_symlink_components(root: &Path, relative: &Path) -> AppResult<()> {
    let mut current = root.to_path_buf();
    for part in relative.components() {
        let Component::Normal(segment) = part else {
            return Err(AppError::PathOutsideRoot);
        };
        current.push(segment);
        if is_symlink(&current)? {
            return Err(AppError::PathOutsideRoot);
        }
    }
    Ok(())
}

fn write_bounded(reader: &mut File, destination: &Path, max_bytes: u64) -> AppResult<()> {
    let mut writer = File::create(destination).map_err(|_| AppError::Internal)?;
    let mut buffer = vec![0_u8; COPY_BUFFER_BYTES];
    let mut written: u64 = 0;
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|_| AppError::InvalidSource)?;
        if read == 0 {
            break;
        }
        written = written.saturating_add(u64::try_from(read).unwrap_or(u64::MAX));
        if written > max_bytes {
            let _ = fs::remove_file(destination);
            return Err(AppError::ModelTooLarge);
        }
        writer
            .write_all(&buffer[..read])
            .map_err(|_| AppError::Internal)?;
    }
    writer.flush().map_err(|_| AppError::Internal)?;
    Ok(())
}

/// [`digest_file`] plus one `asset_digest` debug event: the model, the bytes
/// hashed, how long it took and in which phase (`load` or `commit`). No path.
pub fn digest_asset(path: &Path, model_id: &str, phase: &'static str) -> AppResult<(String, u64)> {
    let started = std::time::Instant::now();
    let result = digest_file(path);
    if let Ok((_, bytes)) = &result {
        tracing::debug!(
            event = "asset_digest",
            model_id,
            bytes,
            micros = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX),
            phase
        );
    }
    result
}

/// `sha256:` plus lowercase hex. sha2 0.11 returns a `hybrid_array::Array`,
/// which has no `LowerHex`; the string is the same as 0.10 produced (T-HASH-02).
pub(crate) fn hex_digest(digest: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut hex = String::with_capacity(7 + 2 * digest.len());
    hex.push_str("sha256:");
    for byte in digest {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// The SHA-256 backend sha2 picks on this CPU: `hardware` when the SHA
/// instructions are present (aarch64 `sha2`, x86 SHA-NI with SSE4.1),
/// otherwise `software`. It mirrors sha2's private `cpufeatures` check and
/// would misreport only under `--cfg sha2_backend="soft"`, which this build
/// never sets.
#[must_use]
pub fn digest_backend() -> &'static str {
    #[cfg(target_arch = "aarch64")]
    {
        if std::arch::is_aarch64_feature_detected!("sha2") {
            return "hardware";
        }
    }
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        if is_x86_feature_detected!("sha") && is_x86_feature_detected!("sse4.1") {
            return "hardware";
        }
    }
    "software"
}

/// T-LOG-01: one info event at startup naming the asset hash backend, so a
/// slow model load on a host without SHA instructions is explained by the log.
pub fn announce_digest() {
    tracing::info!(
        event = "digest_impl",
        algorithm = "sha256",
        backend = digest_backend()
    );
}

pub fn digest_file(path: &Path) -> AppResult<(String, u64)> {
    let mut file = File::open(path).map_err(|_| AppError::InvalidSource)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; COPY_BUFFER_BYTES];
    let mut size: u64 = 0;
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|_| AppError::InvalidSource)?;
        if read == 0 {
            break;
        }
        size = size.saturating_add(u64::try_from(read).unwrap_or(u64::MAX));
        hasher.update(&buffer[..read]);
    }
    Ok((hex_digest(&hasher.finalize()), size))
}

fn replace_file(from: &Path, to: &Path) -> AppResult<()> {
    #[cfg(windows)]
    {
        let _ = fs::remove_file(to);
    }
    fs::rename(from, to).map_err(|_| AppError::Internal)
}

fn valid_digest(value: &str) -> bool {
    value.strip_prefix("sha256:").is_some_and(|digest| {
        digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

#[cfg(test)]
#[path = "asset/unit.rs"]
mod tests;
