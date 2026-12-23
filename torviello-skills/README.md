# torviello-skills

Agent skills for working on Torviello: reusable, tested procedures an agent loads
when a task matches. Each skill is one directory holding a `SKILL.md` (YAML front
matter with `name` and a "Use when…" `description`) and any supporting files it
links to.

## Skills

| Skill | Use when |
|---|---|
| [`engine-improvement-iteration`](engine-improvement-iteration/SKILL.md) | running another iteration on the engine's weak points: design, plan, implement, test, benchmark old vs new, and report with the marked comparison |

## Registration

Claude Code loads project skills from `.claude/skills/`. Each skill here is
registered there as a relative symlink, `.claude/skills/<name> ->
../../torviello-skills/<name>`, so the skill has one copy (GOV-12.07) and the
root holds links only (GOV-12.06 named exception). Adding a skill means adding
its directory here, its link there, and its row in the table above.

## Packaging status

Repository shape only. The intended artifact form is a directory of skills that
can be copied into any agent runtime's skills directory. No manifest, version or
package exists yet, and no packaging evidence exists.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
