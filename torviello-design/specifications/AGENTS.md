# Agents: torviello-design/specifications

torviello-design — Brand identity, design tokens, UI components, and visual assets.

## Instructions

- Scope: Use cases, functional requirements with stable IDs, edge cases, and acceptance criteria.
- Follow the repository root `AGENTS.md` and the normative controls in `torviello-enforcer/`, including the development-workflow controls `GOV-06` through `GOV-10`.
- Keep changes inside this unit and stage; move artifacts across units only with an owner decision.
- Do not weaken tests, specifications, contracts, or evaluation thresholds to make a change pass.
- Update this directory's `README.md` when its contents, interfaces, or validation steps change.
- Run the checks named in the README and report the actual commands, results, and skipped checks.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
