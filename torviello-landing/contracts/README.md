# torviello-landing/contracts

Part of **torviello-landing** — Public landing page and marketing site. Brand message: The execution layer for AI.

## Purpose

Machine-readable interface and event contracts with versioning.

## Expected contents

OpenAPI, JSON Schema, AsyncAPI, or equivalent schema files.

## Validation

Schemas lint or validate in required checks; contract tests verify both sides.

## Status

Active for deployment: `deployment/deploy-contract.json` (v1.0.0) defines the
deploy script interface and is cross-checked by the integration suite on
ticket [0043](../../../torviello-roles/tickets/0043-integrate-landing-page-deployment-to-the-oracle-server.md).
`events/` remains repository shape only.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
