// Copyright (c) 2026 Torviello.
//! An uploaded file on its way to disk: hashed as it comes, never larger than
//! a model may be, and never filling the disk.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use tokio::fs::File;
use tokio::io::AsyncWriteExt;

use super::import::Refusal;
use super::memory;

/// What stays free for the engine and for everything else.
pub const RESERVE_BYTES: u64 = 256 << 20;
/// How much is written between two looks at the disk.
const LOOK_EVERY: u64 = 64 << 20;

/// Whether `bytes` more fit where `folder` is. Where that cannot be told, a
/// full disk is met when writing.
pub async fn fits(folder: &Path, bytes: u64) -> bool {
    memory::disk_free_bytes(folder)
        .await
        .is_none_or(|free| free >= bytes.saturating_add(RESERVE_BYTES))
}

pub struct Sink {
    file: File,
    folder: PathBuf,
    hash: Sha256,
    written: u64,
    looked_at: u64,
    most: u64,
}

impl Sink {
    /// # Errors
    /// When the file cannot be made.
    pub async fn create(path: &Path, most: u64) -> Result<Self, Refusal> {
        Ok(Self {
            file: File::create(path).await.map_err(|_| Refusal::no_room())?,
            folder: path.parent().unwrap_or(path).to_path_buf(),
            hash: Sha256::new(),
            written: 0,
            looked_at: 0,
            most,
        })
    }

    /// # Errors
    /// Past the limit, or with no room left.
    pub async fn push(&mut self, chunk: &[u8]) -> Result<(), Refusal> {
        self.written = self.written.saturating_add(chunk.len() as u64);
        if self.written > self.most {
            return Err(Refusal::too_large(self.most));
        }
        if self.written - self.looked_at >= LOOK_EVERY {
            self.looked_at = self.written;
            if !fits(&self.folder, 0).await {
                return Err(Refusal::no_room());
            }
        }
        self.hash.update(chunk);
        self.file
            .write_all(chunk)
            .await
            .map_err(|_| Refusal::no_room())
    }

    /// The file's sha256 in hex and its length, once it is all on disk.
    ///
    /// # Errors
    /// When the file cannot be written out.
    pub async fn finish(mut self) -> Result<(String, u64), Refusal> {
        self.file.flush().await.map_err(|_| Refusal::no_room())?;
        self.file.sync_all().await.map_err(|_| Refusal::no_room())?;
        let digest = self.hash.finalize();
        let mut hex = String::new();
        for byte in digest {
            let _ = write!(hex, "{byte:02x}");
        }
        Ok((hex, self.written))
    }
}
