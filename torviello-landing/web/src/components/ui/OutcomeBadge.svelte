<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-17: outcome chip. Word + glyph + border style carry the outcome, colour
     only reinforces it; the three outcomes are the same size and weight. -->
<script lang="ts">
  import type { Outcome } from "../../content/benchmark-derive";

  let { outcome }: { outcome: Outcome } = $props();

  const words: Record<Outcome, string> = { win: "Faster", tie: "Level", loss: "Slower" };
  const glyphs: Record<Outcome, string> = { win: "▲", tie: "●", loss: "▼" };
</script>

<span class="tv-outcome" data-outcome={outcome}>
  <span aria-hidden="true">{glyphs[outcome]}</span>
  <span>{words[outcome]}</span>
</span>

<style>
  .tv-outcome {
    display: inline-flex;
    align-items: center;
    gap: var(--tv-space-2);
    padding: var(--tv-space-1) var(--tv-space-3);
    border: 1px solid currentColor;
    border-radius: var(--tv-radius-control);
    font-size: var(--tv-size-label);
    font-weight: var(--tv-weight-semibold);
    line-height: 1.4;
    white-space: nowrap;
  }

  .tv-outcome[data-outcome="win"] {
    color: var(--tv-accent-secondary);
  }

  .tv-outcome[data-outcome="loss"] {
    color: var(--tv-accent-orange-light);
    border-style: double;
    border-width: 3px;
  }

  .tv-outcome[data-outcome="tie"] {
    color: var(--tv-text-primary);
    border-style: dashed;
  }
</style>
