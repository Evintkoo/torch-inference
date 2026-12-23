# Agents: torviello-skills

Read the repository-root `AGENTS.md` and this file before adding or changing a skill.

## Instructions

- One skill per directory, named in lowercase with hyphens. `SKILL.md` front
  matter has `name` (equal to the directory name) and a `description` that
  starts with "Use when" and states only when to use the skill.
- A skill wraps the repository's rules and tools; it never restates or
  overrides a control, contract, or threshold. Cite the control ID instead.
- Commands in a skill must be ones that exist in the repository and that you
  ran. Supporting files hold commands and heavy reference; no committed shell
  scripts (GOV-13).
- Test a skill before committing it: run a baseline scenario without the skill,
  then the same scenario with it, and record both on the ticket.
- Register every skill with a relative symlink in `.claude/skills/` and list it
  in `README.md`, in the same change.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
