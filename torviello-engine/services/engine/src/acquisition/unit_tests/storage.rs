// Copyright (c) 2026 Torviello.
//! F6: a full disk during a download says so and leaves no partial file.
use super::*;

/// Linux only: a real device on which every write finds no space.
#[cfg(target_os = "linux")]
#[test]
fn a_copy_that_finds_no_space_says_so() {
    let dir = crate::runtime::test_support::scratch("storage-full");
    std::fs::write(dir.join("source"), b"bytes").expect("source");
    let mut source = std::fs::File::open(dir.join("source")).expect("open");
    let answer = crate::asset::write_bounded(&mut source, "/dev/full".as_ref(), 64);
    assert!(matches!(answer, Err(AppError::StorageFull)), "{answer:?}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn only_a_lack_of_space_is_reported_as_storage_full() {
    use std::io::{Error, ErrorKind};
    for kind in [ErrorKind::StorageFull, ErrorKind::QuotaExceeded] {
        let mapped = crate::asset::write_failed(&Error::from(kind));
        assert_eq!(mapped.code(), "model.storage_full", "{kind:?}");
    }
    let other = crate::asset::write_failed(&Error::from(ErrorKind::PermissionDenied));
    assert_eq!(other.code(), "internal");
}

/// A 2 MiB file system of its own, detached on drop.
#[cfg(target_os = "macos")]
struct SmallDisk {
    dir: std::path::PathBuf,
}

#[cfg(target_os = "macos")]
impl SmallDisk {
    fn new() -> Self {
        let dir = crate::runtime::test_support::scratch("small-disk");
        let image = dir.join("disk.dmg");
        std::fs::create_dir(dir.join("mount")).expect("mount point");
        hdiutil(
            &["create", "-size", "2m", "-fs", "HFS+", "-volname", "small"],
            &image,
        );
        let mount = dir.join("mount");
        let mount = mount.to_str().expect("utf8");
        hdiutil(&["attach", "-nobrowse", "-mountpoint", mount], &image);
        Self { dir }
    }

    fn root(&self) -> std::path::PathBuf {
        self.dir.join("mount/models")
    }
}

#[cfg(target_os = "macos")]
fn hdiutil(arguments: &[&str], last: &std::path::Path) {
    let status = std::process::Command::new("hdiutil")
        .args(arguments)
        .arg(last)
        .stdout(std::process::Stdio::null())
        .status()
        .expect("hdiutil");
    assert!(status.success(), "hdiutil {arguments:?}");
}

#[cfg(target_os = "macos")]
impl Drop for SmallDisk {
    fn drop(&mut self) {
        let detached = std::process::Command::new("hdiutil")
            .args(["detach", "-force"])
            .arg(self.dir.join("mount"))
            .stdout(std::process::Stdio::null())
            .status();
        if detached.is_ok_and(|status| status.success()) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn a_download_onto_a_full_disk_fails_with_the_reason_and_removes_the_file() {
    let disk = SmallDisk::new();
    // The source leaves too little room on the disk for its own copy.
    let content = vec![7_u8; 1200 * 1024];
    let fixture = Fixture::at(disk.root(), &content, 8 << 20, 4, 2);
    let acquisition = &fixture.acquisition;
    let request = crate::acquisition::DownloadRequest {
        source: Fixture::local(),
        expected_digest: None,
    };
    acquisition.start("demo", request).await.expect("copy");
    no_space(&fixture.wait("demo").await, &disk);

    // And a download larger than the disk has left.
    let body: &'static [u8] = Box::leak(vec![7_u8; 4 << 20].into_boxed_slice());
    let url = super::download::serve(body, "200 OK");
    {
        let mut jobs = acquisition.jobs.lock().await;
        let source = crate::acquisition::Source::Https(url);
        acquisition
            .launch(&mut jobs, "demo", source, sha256_hex(body))
            .await;
    }
    no_space(&fixture.wait("demo").await, &disk);
    assert!(!acquisition.store.is_ready("demo"));
}

/// The disk fills between the download and the manifest of the model.
#[cfg(target_os = "macos")]
#[test]
fn a_manifest_that_finds_no_space_takes_the_model_file_with_it() {
    let disk = SmallDisk::new();
    let store = AssetStore::new(&disk.root(), 8 << 20).expect("store");
    let staged = store.staging_path("download").expect("path");
    std::fs::write(&staged, vec![7_u8; 256 * 1024]).expect("staged");
    std::fs::create_dir(disk.root().join("demo")).expect("model dir");
    let mut filler = std::fs::File::create(disk.root().join("filler")).expect("filler");
    for block in [65_536, 4_096, 512] {
        while filler.write_all(&vec![0_u8; block]).is_ok() {}
    }
    let checked = (sha256_hex(&vec![7_u8; 256 * 1024]), 256 * 1024);
    let answer = store.install(&staged, "demo", checked);
    assert!(matches!(answer, Err(AppError::StorageFull)), "{answer:?}");
    assert!(!disk.root().join("demo/asset.bin").exists());
}

#[cfg(target_os = "macos")]
fn no_space(job: &crate::acquisition::DownloadJob, disk: &SmallDisk) {
    assert_eq!(job.state, DownloadState::Failed);
    assert_eq!(job.error_code, Some("model.storage_full"));
    assert_eq!(job.safe_message, Some("not enough disk space"));
    let parts = std::fs::read_dir(disk.root().join(crate::asset::STAGING_DIR))
        .expect("staging")
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "part"))
        .count();
    assert_eq!(parts, 0);
}
