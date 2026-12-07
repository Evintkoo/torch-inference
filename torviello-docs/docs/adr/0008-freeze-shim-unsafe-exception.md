# ADR 0008: Freeze shim crate and its unsafe exception

## Status

Accepted. Date: 2026-12-07. Owner: engine-performance. Owner direction: 2026-12-04
(ticket 0067, plan 2026-12-04-resnet18-win-over-tuned-rivals: a frozen asset,
then a channels-last asset, then a native freeze shim as a separate crate with a
recorded unsafe exception; the main crate keeps `unsafe_code = forbid`).
Built under ticket 0065, plan 2026-12-07-custom-compute-optimization, lever C5,
requirement FR-C4.

## Context

`torch::jit::freeze_module` and `optimize_for_inference` are not exposed by
`tch` 0.27 or `torch-sys`. Calling them needs a C++ shim and therefore the
`unsafe` keyword at the Rust to C boundary. The workspace sets
`unsafe_code = "forbid"` and the rule CQ-03 limits the keyword.

## Decision

- A separate workspace member, `torviello-engine/crates/freeze-shim`, holds a
  C++ file (`shim.cpp`, built by `build.rs` with the `cc` crate against the
  libtorch in `LIBTORCH`) with one function that loads a TorchScript file,
  freezes it (optionally optimizes it) and saves a new file, returning a status
  code. No pointer to a libtorch object crosses the boundary, so the safe
  wrapper is `freeze_to(src, dst, optimize) -> Result<(), ShimError>`.
- The crate sets `unsafe_code = "allow"` in its own `Cargo.toml`. This is the
  recorded exception: exactly one file, `crates/freeze-shim/src/lib.rs`, may
  contain the keyword, with a `// SAFETY:` comment at every use.
- The engine uses it only behind the cargo feature `freeze-shim` (default off)
  and the config flag `freeze_at_load` (default false). Flag on without the
  feature is refused at startup with exit status 2. The main crate and every
  other crate keep `unsafe_code = "forbid"` and contain no `unsafe` token.
- The frozen copy lives only beside the asset (never in a shared temp dir). It is
  written to an exclusive-create, randomly named partial file, and refused when the
  cache path is a symlink or foreign-owned. A `.sha256` sidecar is verified before
  every reuse. A read-only model directory with no valid cache refuses the load
  (`freeze_failed`). The owner check compares with the source asset's owner, and
  a writer who owns the model directory can still swap files between the check and
  the load; that directory is the trust boundary.
- Enforcement: the enforcer control CQ-03 (`code-quality/tests/test_03_*.py`
  and its generator) now fails for the keyword in any Rust file other than the
  one allow-listed path, and for any use in that file without its own SAFETY
  comment; this is stricter than the previous global count. The crate test
  `tests/unsafe_guard.rs` checks the same, that only this crate allows the
  lint, and that its clippy table equals the workspace's.

## Consequences

- The exception is one file of about 80 lines; widening it needs a new ADR and
  an edit of the allow-list in the enforcer.
- A machine with no libtorch still builds the workspace: without `LIBTORCH`
  the crate compiles without its native part and answers `Unavailable`.
- No speedup is claimed: the paired spike (ticket 0065) found freeze adds
  nothing over the shipped channels-last asset. The lever exists to be measured.
