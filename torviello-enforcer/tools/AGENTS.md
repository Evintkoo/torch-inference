# Agents: torviello-enforcer/tools

Scope: rule-test generation and the accelerator claims lint.

## Instructions

- Keep generated tests self-contained, repo-wide, and language-agnostic.
- Do not add a shared helper module or weaken an assertion to make a check pass.
- Keep the check mapping traceable to the rule documents and their clauses.
- Regenerate and run `uv run --locked pytest` after changing a bundle or mapping.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
