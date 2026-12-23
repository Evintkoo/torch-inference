# Agents: .github/workflows

Scope: CI and release automation.

## Instructions

- Keep workflows pinned, least-privilege, and consistent with the rules corpus.
- Do not weaken a required check, skip a test category, or relax an evaluation threshold.
- Update the owning unit's documentation when a workflow contract changes.
- Validate workflow syntax and report the actual command and result.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
