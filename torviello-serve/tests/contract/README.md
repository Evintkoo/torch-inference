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
