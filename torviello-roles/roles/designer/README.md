# Designer

**Role id:** `designer`  
**Accountable for:** executing the interface work — flows, states, error and
recovery behavior, accessibility criteria, and the usability evidence behind
them.

## Documents

1. [Execution contract](01-execution-contract.md)
2. [Interface states and flows](02-interface-states-and-flows.md)
3. [Accessibility and usability evidence](03-accessibility-and-usability-evidence.md)
4. [UI principles and atomic design](04-ui-principles-and-atomic-design.md)
5. [Functional design](05-functional-design.md)

This is an execution role. The designer defines what each capability does
(functional design), writes the state machines, the copy, and the acceptance
checks for interface behavior, designs every atomic level through a required
design sheet, verifies implementations against them, and runs the usability
and accessibility passes. It does not decide scope, approve releases, or
accept residual risk.

Standards baseline: functional design before visual work; the seven UI
principles (hierarchy, progressive disclosure, consistency, contrast,
accessibility, proximity, alignment); WCAG 2.2 AA; atomic design composition
with a mandatory design sheet per level; and W3C-model design tokens for all
theming and configurability.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
