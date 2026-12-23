# torviello-serve/tests/contract

Part of **torviello-serve** — Model serving layer. Brand message: Serve models with predictable behavior.

## Purpose

Contract tests for interfaces and events.

## Expected contents

Consumer and provider checks against the approved schemas.

## Validation

Both sides validate against the same contract version.

## Status

- `test_deploy_manifests.py`: deployment artifacts against the engine config. Run from the repository root with `uv run --directory torviello-serve --locked pytest`. Needs `uv` and `kubectl` (render only, no cluster).

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
