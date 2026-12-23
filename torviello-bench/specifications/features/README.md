# Benchmark feature specifications

Executable or reviewable scenarios that specify observable benchmark and claim behavior.

## Contents

- `competitive-performance-and-footprint.feature` — competitive claim envelope and footprint budgets.

## Conventions

- Put requirement IDs in the feature tags and scenario text.
- Use Given/When/Then with observable outcomes.
- Keep scenarios free of harness implementation detail that belongs in contracts or design.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
