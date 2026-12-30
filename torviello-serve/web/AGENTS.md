# Agents: torviello-serve/web

The page of Torviello Serve, part of **torviello-serve**.

## Instructions

- Follow the repository root `AGENTS.md`, `../AGENTS.md` and the normative controls in `torviello-enforcer/`, including `GOV-06` through `GOV-10`.
- The page talks only to the calls written in `../contracts/serve-api.md`. A screen that needs more changes that file first.
- Keep the page able to run under `Content-Security-Policy: default-src 'self'; img-src 'self' blob:`: no inline script, no `data:` asset, no other host.
- Text from models, files and errors is shown as text, never as HTML.
- Keep the unit `README.md` aligned with the actual layout and validation commands.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
