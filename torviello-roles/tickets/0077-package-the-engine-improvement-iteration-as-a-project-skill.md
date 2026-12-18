+++
id = "0077"
title = "Package the engine improvement iteration as a project skill in a new torviello-skills unit"
status = "in_progress"
priority = "P2"
owner = "engineer"
created = "2026-12-16"
updated = "2026-12-16"
requirements = []
controls = ["GOV-11", "GOV-12", "GOV-13"]
depends_on = []
labels = []
+++
## Outcome

The engine improvement iteration (design, plan, execute, test, benchmark old vs new, report with a marked
comparison) is a tested project skill, `torviello-skills/engine-improvement-iteration`, that Claude Code loads
from `.claude/skills/`.

## Acceptance

- [x] `torviello-skills/` unit with README (packaging status) and AGENTS.md; root README and GOV-12.06 name it and the `.claude/skills/` link exception.
- [x] The skill is listed by Claude Code through the `.claude/skills/` symlink.
- [x] Baseline without the skill recorded; the same scenarios with the skill deliver both report sets with the harness commands and recheck SLOWER rows before claiming them.
- [x] Every command the skill cites exists and was run at least once; `compare typical` and `compare_report` are tested.
- [ ] The full GOV-12 repo test ran green (deferred: host load 48-72 on 2026-12-16; conditions checked by hand).

## Log

- 2026-12-16 — created
- 2026-12-16 — started
- 2026-12-16 — Owner direction 2026-12-16: create a new unit torviello-skills/ holding the project's agent skills, and register each skill under .claude/skills/ so Claude Code loads it (GOV-12.03 new unit, GOV-12.06 named root exception for .claude/skills/ links only).
- 2026-12-16 — RED baseline (2 sonnet agents, no skill): both stayed honest about overlap and single-run sweeps, but neither delivered the previous report's structure (one would make charts only if under 5 minutes, the other invented new file names and put the plan in docs/superpowers/plans/), one called 5-cycle load/unload rows a real regression without a recheck, neither used the harness commands or opened a ticket. The skill is written as a recipe against these gaps.
- 2026-12-16 — Added benchlib.process_eval.compare_report (generic old-vs-new comparison Markdown with an optional hand-written head) and its test; regenerated 2026-12-15-weak-point-proofs/weak-point-results.md from results-head.md with it. Bench pytest: 25 passed. The commands.md bench() prefix reproduces interleaved.json byte-for-byte (sorted JSON compare).
- 2026-12-16 — Registration checked: after creating .claude/skills/engine-improvement-iteration -> ../../torviello-skills/engine-improvement-iteration, Claude Code listed the skill in its available skills in this session.
- 2026-12-16 — GREEN (same 2 scenarios, sonnet, with the skill): both delivered report sets A and B via report.py, compare_charts and compare_report, both ran the recheck before writing about the 5-cycle SLOWER rows, neither compared across days. REFACTOR from the second agent's gap list: host-gate defaults and 'never raise the limits', baseline binary = the last report's binary_sha256, blocked/out-of-scope endings, date-collision suffix, scaling-direction rule, the torchscript clippy run, concrete --build and inventory commands, and a new 'compare typical' subcommand (test failed first; mutation min->max fails it; on the real runs it picks new-1, matching the manual choice).
- 2026-12-16 — Checks: bench pytest (test_process_eval.py) passed (25 before typical, typical tests pass); ruff clean on compare.py, compare_report.py, compare_charts.py; enforcer test_rules_format/readme/agents and test_ticket_store 15 passed. The repo-scanning governance/tests suite was stopped after 8 minutes because host load was 48-72 (limit 20); its GOV-12 assertions (unit README states packaging, AGENTS.md root sentence intact, no root manifest) were checked by hand.
