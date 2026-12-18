// Copyright (c) 2026 Torviello.
//! Safe wrapper over `torch::jit::freeze_module` and `torch::jit::freeze`
//! (ticket 0065, C5). tch 0.27 exposes neither. This is the one file of the
//! workspace allowed the keyword (owner direction 2026-12-04, ADR 0008); files go
//! in and out by path, so no pointer to a libtorch object crosses the boundary.
#[cfg(shim_native)]
use std::ffi::c_char;
use std::ffi::{CString, c_int};
use std::fmt;
use std::path::Path;

/// Why a freeze did not produce a file. No libtorch text is carried: messages
/// can name files and tensors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShimError {
    /// Built without `LIBTORCH`: the native part does not exist.
    Unavailable,
    /// A path that cannot be handed to C (not UTF-8 or contains a NUL).
    InvalidPath,
    /// The source is missing or not a `TorchScript` archive.
    Load,
    /// libtorch rejected the module while freezing or optimizing.
    Freeze,
    /// The destination could not be written.
    Save,
}

impl fmt::Display for ShimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unavailable => "freeze shim not built",
            Self::InvalidPath => "path not usable",
            Self::Load => "source did not load",
            Self::Freeze => "freeze failed",
            Self::Save => "destination not written",
        })
    }
}

impl std::error::Error for ShimError {}

// SAFETY: the declaration matches shim.cpp exactly (two C strings and an int in,
// an int out); the symbol is compiled into this crate by build.rs.
#[cfg(shim_native)]
unsafe extern "C" {
    fn torviello_freeze_file(src: *const c_char, dst: *const c_char, optimize: c_int) -> c_int;
}

fn c_path(path: &Path) -> Result<CString, ShimError> {
    CString::new(path.to_str().ok_or(ShimError::InvalidPath)?).map_err(|_| ShimError::InvalidPath)
}

/// Freeze the `TorchScript` module at `src` and write it to `dst`; with
/// `optimize` also run the frozen-graph optimizations (conv-batchnorm and
/// conv-add/mul folding). The result always loads back on every platform:
/// `optimize_for_inference` is not used, because its MKLDNN rewrite (Linux x86)
/// is not serializable. `dst` is overwritten; `src` is never touched.
pub fn freeze_to(src: &Path, dst: &Path, optimize: bool) -> Result<(), ShimError> {
    let (src, dst) = (c_path(src)?, c_path(dst)?);
    call(&src, &dst, c_int::from(optimize))
}

#[cfg(shim_native)]
fn call(src: &CString, dst: &CString, optimize: c_int) -> Result<(), ShimError> {
    // SAFETY: `src` and `dst` are NUL-terminated and outlive the call; the
    // function only reads them, catches every C++ exception itself and returns
    // a status code, so nothing unwinds into Rust.
    let status = unsafe { torviello_freeze_file(src.as_ptr(), dst.as_ptr(), optimize) };
    match status {
        0 => Ok(()),
        1 => Err(ShimError::Load),
        3 => Err(ShimError::Save),
        _ => Err(ShimError::Freeze),
    }
}

#[cfg(not(shim_native))]
fn call(_src: &CString, _dst: &CString, _optimize: c_int) -> Result<(), ShimError> {
    Err(ShimError::Unavailable)
}
