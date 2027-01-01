# torviello-serve/contracts

Part of **torviello-serve** — Model serving layer. Brand message: Serve models with predictable behavior.

## Purpose

Machine-readable interface and event contracts with versioning.

## Expected contents

OpenAPI, JSON Schema, AsyncAPI, or equivalent schema files.

## Validation

Schemas lint or validate in required checks; contract tests verify both sides.

## Status

[openapi.yaml](openapi.yaml) says what the Serve program answers, and [serve-api.md](serve-api.md) explains it for the
page. The program and the page are built. The program's contract tests (`../tests/contract/`) hold its refusals and what
it passes on to the engine. The status, models, requests, activity, logs and settings answers are recorded from the real
program (`../tests/integration/answers.rs`), and the page's tests hold the recording against `openapi.yaml`
(`../web/tests/unit/recorded.test.ts`); the other answers are not compared with it. One test holds the version in
`openapi.yaml` to the engine's.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
