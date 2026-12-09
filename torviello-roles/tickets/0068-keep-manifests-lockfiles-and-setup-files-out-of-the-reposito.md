+++
id = "0068"
title = "Keep manifests, lockfiles and setup files out of the repository root"
status = "in_progress"
priority = "P2"
owner = "engineer"
created = "2026-12-04"
updated = "2026-12-04"
requirements = ["RP-016"]
controls = ["GOV-12"]
depends_on = []
labels = ["cleanup"]
+++
## Outcome

Owner direction 2026-12-04: no toml and setups in root, all in modules. Rule GOV-12.08 added with a failing-first check. Stage A moved the Python project (pyproject, uv.lock, ruff, python-version) to torviello-enforcer and the console web tooling to torviello-landing/web/console, and updated justfile, CI and README. Stage B moves the Rust workspace (Cargo.toml/lock, clippy, rustfmt, .cargo, target) to torviello-engine after benchmark campaign 3, because the benchmark uses target/release.

## Acceptance

- [ ] GOV-12.08 test passes with no manifest
- [ ] lockfile or tool config at the root
- [ ] just verify and CI commands name the module they use
- [ ] bench default binary path
- [ ] Dockerfile and CI libtorch path follow the Rust workspace move

## Log

- 2026-12-04 — created
