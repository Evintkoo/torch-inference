# Agents: GitHub automation

- Keep workflow permissions limited to the job's needs; rules validation requires read-only repository access.
- Pin third-party actions to verified full commit SHAs and include the corresponding release tag as a comment.
- Keep CI commands aligned with the documented local `uv` commands and lockfile.
- Treat workflow files as executable code: inspect every trigger, permission, expression, action reference, and shell command before changing them.

## What this directory holds

Repository automation configuration. Workflows in `workflows/` run read-only checks on pull requests and pushes to `main`. Local contributors run the same locked enforcer suite with `uv sync --locked` and `uv run --locked pytest`.

Do not add a `README.md` here: GitHub shows `.github/README.md` as the repository front page, ahead of the root `README.md`.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
