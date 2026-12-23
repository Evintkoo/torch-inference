+++
id = "0082"
title = "Serve a built-in web UI from the engine at /ui"
status = "done"
priority = "P2"
owner = "engineer"
created = "2026-12-22"
updated = "2026-12-23"
requirements = ["ENG-016", "ENG-021", "ENG-024"]
controls = []
depends_on = []
labels = []
+++
## Outcome

The engine serves a built-in web UI at /ui on the feature branch feat/engine-web-ui; merging it needs the owner.

## Acceptance

- [x] WEB-UI-001 to WEB-UI-015 in torviello-engine/specifications/web-ui.md hold.

## Log

- 2026-12-22 — created
- 2026-12-22 — started
- 2026-12-22 — tests first: tests/contract/test_web_ui.rs ran red (7 failed, 1 passed: the API token guard), then green (8 passed). Also passed: lib 238, router_parity 2, first_slice 16, and clippy -D warnings and fmt check.
- 2026-12-22 — browser check, headless Chrome against the real engine (torchscript debug build, demo fixture models): WEB-UI-009 to 012 observed. It found and led to fixes for two defects: a task screen preselected an unloaded model, and boxes were drawn on an EXIF-rotated picture.
- 2026-12-22 — found, not fixed (torviello-design unit): brand/favicon.svg renders as a few pixels in the corner of its view box; the UI uses brand/logo-mark.svg instead.
- 2026-12-22 — open: the /ui routes are not in openapi.yaml; no run with real (trained) models.
- 2026-12-22 — fixed a routing test that could not fail (no token, so unknown paths answered 401); two mutants (a bogus path) now fail it, and the restored files pass 8 of 8.
- 2026-12-23 — owner follow-up: /ui routes added to openapi.yaml (test red first), 413 upload message names INFERENCE_MAX_BODY_BYTES, model list stacks on narrow screens. Browser check at 1.2, 5 and 40 MiB and at 320 and 390 px observed WEB-UI-014 and 015.
- 2026-12-23 — CI gate steps run locally on macOS: fmt, clippy --all-features, test --workspace (434 passed), both profile builds, contracts check, status tester, packaging validate, ruff, enforcer (497 passed, 2 skipped). The first full run found three defects of this change (two pinned operation counts, the word the freeze-shim guard scans for), all fixed. Not run: coverage, metal and vulkan builds.
- 2026-12-23 — closed: the owner asked for the merge. Evidence: PR #61 merged into main at c2e3a509, all checks green, main CI success. Not verified: trained models, Safari, phones.
