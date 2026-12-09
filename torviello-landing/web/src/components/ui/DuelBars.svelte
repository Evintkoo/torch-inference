<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-17 story: the hero comparison of a workload. Two huge numerals and two
     thick bars from zero on one scale, the multiple in words with its outcome
     badge, and a one-line takeaway. Engine in the accent, rival neutral. All
     content is text; the svg is the picture. -->
<script lang="ts">
  import type { Outcome } from "../../content/benchmark-derive";
  import type { Side } from "../../content/benchmark-story";
  import OutcomeBadge from "./OutcomeBadge.svelte";

  interface Props {
    engine: Side;
    rival: Side;
    multiple: string;
    outcome: Outcome;
    context: string;
    takeaway: string;
    uid: string;
  }

  let { engine, rival, multiple, outcome, context, takeaway, uid }: Props = $props();

  const max = $derived(Math.max(1e-9, engine.value, rival.value));
  const pct = (n: number): string => `${Math.round((n / max) * 10000) / 100}%`;
</script>

<figure class="tv-duel" aria-labelledby="{uid}-cap">
  <figcaption class="tv-duel__cap" id="{uid}-cap">When {context}</figcaption>
  {#each [{ side: engine, key: "engine" }, { side: rival, key: "rival" }] as row (row.key)}
    <div class="tv-duel__side" data-side={row.key}>
      <p class="tv-duel__name">{row.side.name}</p>
      <p class="tv-duel__figure"><span>{row.side.figure}</span> <small>{row.side.unit}</small></p>
      <svg class="tv-duel__svg" width="100%" height="22" aria-hidden="true" focusable="false">
        <title>{row.side.name}: {row.side.figure} {row.side.unit}</title>
        <rect class="tv-duel__track" x="0%" y="9" width="100%" height="4" rx="2" />
        <rect class="tv-duel__bar" data-side={row.key} x="0%" y="2" width={pct(row.side.value)} height="18" rx="4" />
        <line class="tv-duel__zero" x1="0" x2="0" y1="0" y2="22" />
      </svg>
    </div>
  {/each}
  <div class="tv-duel__result">
    <p class="tv-duel__multiple">{multiple}</p>
    <OutcomeBadge {outcome} />
  </div>
  <p class="tv-duel__takeaway">{takeaway}</p>
</figure>

<style>
  .tv-duel {
    margin: 0;
    display: grid;
    gap: var(--tv-space-6);
  }

  .tv-duel__cap {
    color: var(--tv-text-muted);
    font-size: var(--tv-size-body);
  }

  .tv-duel__side {
    display: grid;
    gap: var(--tv-space-2);
  }

  .tv-duel__name {
    margin: 0;
    color: var(--tv-text-muted);
    font-size: var(--tv-size-body);
  }

  .tv-duel__side[data-side="engine"] .tv-duel__name {
    color: var(--tv-action-primary);
    font-weight: var(--tv-weight-semibold);
  }

  .tv-duel__figure {
    margin: 0;
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--tv-space-1) var(--tv-space-3);
  }

  .tv-duel__figure span {
    font-family: var(--tv-font-mono);
    font-size: clamp(48px, 11vw, 112px);
    font-weight: var(--tv-weight-semibold);
    letter-spacing: -0.04em;
    line-height: 1;
  }

  .tv-duel__figure small {
    color: var(--tv-text-muted);
    font-size: var(--tv-size-label);
  }

  .tv-duel__svg {
    display: block;
    overflow: visible;
  }

  .tv-duel__track {
    fill: var(--tv-border-panel);
  }

  .tv-duel__bar[data-side="engine"] {
    fill: var(--tv-action-primary);
  }

  .tv-duel__bar[data-side="rival"] {
    fill: color-mix(in srgb, var(--tv-text-primary) 45%, var(--tv-surface-base));
  }

  .tv-duel__zero {
    stroke: var(--tv-text-muted);
  }

  .tv-duel__result {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--tv-space-3) var(--tv-space-6);
  }

  .tv-duel__multiple {
    margin: 0;
    font-size: clamp(28px, 6vw, 56px);
    font-weight: var(--tv-weight-semibold);
    letter-spacing: -0.03em;
    line-height: 1.05;
  }

  .tv-duel__takeaway {
    margin: 0;
    color: var(--tv-text-muted);
    font-size: calc(var(--tv-size-body) * 1.125);
    line-height: 1.5;
  }
</style>
