// Copyright (c) 2026 Torviello.
//! What `CoreML` compiled, and the verdict on it. A verdict holds for the graphs
//! that were there, reached with this engine, ONNX Runtime, macOS and chip.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

/// Beside what was compiled.
const MARKER: &str = "answers";
const AGREES: &str = "agrees";
const DIFFERS: &str = "differs";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Verdict {
    Agrees,
    Differs,
}

/// The system's build and the chip, or `None` when it does not say: on macOS
/// what a compiled graph depends on. Elsewhere there is no Neural Engine, and the
/// marker keeps its form.
fn host() -> Option<&'static str> {
    static HOST: OnceLock<Option<String>> = OnceLock::new();
    HOST.get_or_init(|| {
        let ask = |command: &[&str]| {
            let output = std::process::Command::new(command[0])
                .args(&command[1..])
                .output()
                .ok()?;
            let said = String::from_utf8(output.stdout).ok()?;
            Some(said.trim().to_owned()).filter(|said| !said.is_empty())
        };
        let (build, chip): (&[&str], &[&str]) = if cfg!(target_os = "macos") {
            (
                &["/usr/sbin/sysctl", "-n", "kern.osversion"],
                &["/usr/sbin/sysctl", "-n", "machdep.cpu.brand_string"],
            )
        } else {
            (&["uname", "-r"], &["uname", "-m"])
        };
        Some(format!("system {}\nchip {}\n", ask(build)?, ask(chip)?))
    })
    .as_deref()
}

fn made_with() -> Option<String> {
    let runtime = ort::info().replace('\n', " ");
    Some(format!(
        "engine {}\nonnxruntime {runtime}\n{}",
        env!("CARGO_PKG_VERSION"),
        host()?
    ))
}

/// The compiled graphs: ONNX Runtime keeps a folder per model path, and in it
/// one per part of the graph. Sorted.
pub(super) fn entries(dir: &Path) -> Vec<String> {
    let folders = |dir: &Path| {
        let listed = fs::read_dir(dir).into_iter().flatten().flatten();
        listed
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .collect::<Vec<_>>()
    };
    let mut found: Vec<String> = folders(dir)
        .iter()
        .flat_map(|key| {
            folders(&key.path()).into_iter().map(|part| {
                let (key, part) = (key.file_name(), part.file_name());
                format!("{}/{}", key.to_string_lossy(), part.to_string_lossy())
            })
        })
        .collect();
    found.sort();
    found
}

/// The verdict kept in `dir`, with what it was reached with and on.
fn read(dir: &Path) -> Option<(Verdict, String, String)> {
    let text = fs::read_to_string(dir.join(MARKER)).ok()?;
    let (verdict, rest) = text.split_once('\n')?;
    let verdict = match verdict {
        AGREES => Verdict::Agrees,
        DIFFERS => Verdict::Differs,
        _ => return None,
    };
    let (stamp, listed) = rest.split_once("entries ")?;
    Some((verdict, stamp.to_owned(), listed.trim_end().to_owned()))
}

/// Longer than any load takes: what is older was left by one that was killed.
const ABANDONED: Duration = Duration::from_hours(1);

/// A folder of this load's own to compile in, so that nothing is listed that it
/// did not compile, and another engine at work on the model is not disturbed.
pub(super) fn workspace(dir: &Path) -> PathBuf {
    let mut name = dir.file_name().unwrap_or_default().to_os_string();
    name.push(".new-");
    name.push(uuid::Uuid::new_v4().to_string());
    dir.with_file_name(name)
}

/// Remove the folders that loads long dead were compiling in, for any input
/// size. A young one may be another engine's, at work now. A link is not a
/// folder of ours: its own type is asked, and nothing behind it is touched.
pub(super) fn sweep(cache: &Path) {
    let inside = fs::read_dir(cache).into_iter().flatten().flatten();
    for entry in inside {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let ours = name.starts_with("static-")
            && name.contains(".new-")
            && entry.file_type().is_ok_and(|kind| kind.is_dir());
        let abandoned = ours
            && entry
                .metadata()
                .and_then(|data| data.modified())
                .is_ok_and(|at| at.elapsed().is_ok_and(|age| age > ABANDONED));
        if abandoned {
            discard(&entry.path());
        }
    }
}

/// Whether the disk that `dir` is on takes no more. Asked after a failed build:
/// neither ONNX Runtime nor `CoreML` says why.
pub(super) fn disk_full(dir: &Path) -> bool {
    let Some(there) = dir.ancestors().find(|folder| folder.is_dir()) else {
        return false;
    };
    let probe = there.join(format!(".space-{}", uuid::Uuid::new_v4().simple()));
    let written = fs::write(&probe, vec![0_u8; 1 << 16]);
    let _ = fs::remove_file(probe);
    written.is_err_and(|error| crate::asset::is_full(&error))
}

/// Put what `work` holds in place of `dir`. When another engine got there first,
/// theirs stays.
pub(super) fn publish(work: &Path, dir: &Path) {
    let _ = fs::remove_dir_all(dir);
    if fs::rename(work, dir).is_err() {
        discard(work);
    }
}

pub(super) fn discard(work: &Path) {
    let _ = fs::remove_dir_all(work);
}

/// The verdict that holds for the graphs in `dir` as they are now.
pub(super) fn verdict(dir: &Path) -> Option<Verdict> {
    let (verdict, stamp, listed) = read(dir)?;
    let now = entries(dir);
    (Some(stamp) == made_with() && !now.is_empty() && listed == now.join(",")).then_some(verdict)
}

/// Keep the verdict. Unwritten, it is only compared again at the next load.
pub(super) fn keep(dir: &Path, agrees: bool) {
    let Some(stamp) = made_with() else {
        return;
    };
    let verdict = if agrees { AGREES } else { DIFFERS };
    let text = format!("{verdict}\n{stamp}entries {}\n", entries(dir).join(","));
    let _ = fs::write(dir.join(MARKER), text);
}
