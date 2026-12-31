// Copyright (c) 2026 Torviello.
//! What `CoreML` compiled, and the verdict on it. A verdict holds for the graphs
//! that were there, reached with this engine, ONNX Runtime, macOS and chip.
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

/// Beside what was compiled.
const MARKER: &str = "answers";
const AGREES: &str = "agrees";
const DIFFERS: &str = "differs";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Verdict {
    Agrees,
    Differs,
}

/// The macOS build and the chip, or `None` when the system does not say.
fn host() -> Option<&'static str> {
    static HOST: OnceLock<Option<String>> = OnceLock::new();
    HOST.get_or_init(|| {
        let ask = |name| {
            let output = std::process::Command::new("/usr/sbin/sysctl")
                .args(["-n", name])
                .output()
                .ok()?;
            let said = String::from_utf8(output.stdout).ok()?;
            Some(said.trim().to_owned()).filter(|said| !said.is_empty())
        };
        let (build, chip) = (ask("kern.osversion")?, ask("machdep.cpu.brand_string")?);
        Some(format!("macos {build}\nchip {chip}\n"))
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

/// Remove what was compiled for a verdict reached with something else: a graph
/// from another system is compiled anew and compared, never taken over.
pub(super) fn discard_if_outdated(dir: &Path) {
    let outdated =
        read(dir).is_some_and(|(_, stamp, _)| made_with().is_some_and(|now| now != stamp));
    if outdated {
        let _ = fs::remove_dir_all(dir);
    }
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
