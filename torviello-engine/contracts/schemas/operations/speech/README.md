# Speech operations

Part of **torviello-engine** — Core PyTorch inference runtime.

## Purpose

Generated request and response schemas for speech operations.

This directory is governed by [HPA-4](../../../../../torviello-enforcer/requirements/assurance-standard.md); presence of generated artifacts is not evidence of handler behavior or conformance.

## Contents

- `synthesizeSpeech` request and response schemas
- `streamSpeech` request and response schemas
- `transcribeSpeech` request and response schemas
- `audioWebSocket` request and response schemas
- `synthesizeSpeechAlias` request and response schemas
- `streamSpeechAlias` request and response schemas
- `transcribeSpeechAlias` request and response schemas
- Each `*.schema.json` file is one schema for one operation and status.

## Generation

Generated JSON Schema files are produced from `contracts/openapi.yaml`, `contracts/events/catalog.yaml`, and `contracts/schemas/common/http-status.yaml`. Run:

```sh
uv run python torviello-engine/contracts/tools/contracts.py generate
```

Do not edit generated `*.schema.json` files directly; `contracts.py check` fails on stale or orphan files.

## Validation

```sh
uv run python torviello-engine/contracts/tools/contracts.py check
uv run pytest -q torviello-enforcer/test_contract_artifacts.py
```

## Status

Generated from `openapi.yaml`. Not evidence that the operation is implemented or conformant.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
