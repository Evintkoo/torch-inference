# torviello-serve/contracts

Part of **torviello-serve** — Model serving layer. Brand message: Serve models with predictable behavior.

## Purpose

Machine-readable interface and event contracts with versioning.

## Expected contents

OpenAPI, JSON Schema, AsyncAPI, or equivalent schema files.

## Validation

Schemas lint or validate in required checks; contract tests verify both sides.

## Status

[serve-api.md](serve-api.md) is the interface between the page and the Serve program. The page follows it; the program is not
built, so nothing verifies the server side yet.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
