<!-- Copyright (c) 2026 Torviello. -->
<!-- Landing redesign (ticket 0041, LP-04): the proof band. Without benchmark
     data, three metric slots stay an em-dash marked data-pending and the
     footnote says so (no claimed numbers). With benchmark data (LP-17) the
     band shows the derived headline, the faster/level/slower counts, the
     LOCAL-ONLY label and a link to the report page. Ticket 0071 (LP-18):
     the counts are drawn as a tally strip, one cell per comparison; the three
     counts are its key. Above it, one bar pair per test: the engine's answers
     per second against the fastest rival server's, at the busiest load. No
     photograph: every mark on this band is a measurement. -->
<script lang="ts">
  import type { ProofSummary } from "../../content/benchmark-derive";
  import { fmtRps } from "../../content/benchmark-derive";
  import type { ProofMetric } from "../../content/types";
  import Button from "../ui/Button.svelte";

  interface Props {
    metrics: readonly ProofMetric[];
    /** Present only when the build carries benchmark data. */
    summary?: ProofSummary | null;
    /** Relative link to the report page. */
    reportHref?: string;
    /** What build the figures were measured on (LP3-10). */
    build?: string;
  }

  let { metrics, summary = null, reportHref = "./benchmark/", build = "" }: Props = $props();

  /** Bar length as a share of the longer figure in the pair. */
  const share = (value: number, other: number): number => (Math.max(value, other) === 0 ? 0 : (value / Math.max(value, other)) * 100);
</script>

<section class="tv-proof" id="performance" aria-labelledby="tv-proof-title">
  <h2 class="tv-section__title" id="tv-proof-title">Numbers, not claims.</h2>
  {#if summary}
    <p class="tv-proof__headline">{summary.headline}</p>
    <ul
      class="tv-proof__bars"
      aria-label="Answers per second, the engine against the fastest rival server, {summary.barsConcurrency} at once"
    >
      {#each summary.bars as bar (bar.title)}
        <li class="tv-proof__bar" data-outcome={bar.outcome}>
          <span class="tv-proof__bar-title">{bar.title}</span>
          <span class="tv-proof__bar-lines">
            <span class="tv-proof__line">
              <span class="tv-proof__fill tv-proof__fill--engine" style:--share={share(bar.engine, bar.rival)}></span>
              <span class="tv-proof__figure">{fmtRps(bar.engine)}</span>
            </span>
            <span class="tv-proof__line">
              <span class="tv-proof__fill tv-proof__fill--rival" style:--share={share(bar.rival, bar.engine)}></span>
              <span class="tv-proof__figure tv-proof__figure--rival">{fmtRps(bar.rival)} · {bar.rivalName}</span>
            </span>
          </span>
          <span class="tv-proof__multiple">{bar.multiple}</span>
        </li>
      {/each}
    </ul>
    <p class="tv-proof__scale">
      Orange: Torviello engine. Grey: the fastest rival server in that test. Answers per second, {summary.barsConcurrency} requests at once.
    </p>
    <div class="tv-proof__tally" aria-hidden="true">
      {#each summary.outcomes as outcome, index (index)}
        <span class="tv-proof__cell" data-outcome={outcome}></span>
      {/each}
    </div>
    <dl class="tv-proof__grid tv-proof__grid--key">
      {#each summary.slots as slot (slot.label)}
        <div class="tv-proof__slot" data-outcome={slot.outcome}>
          <dt class="tv-proof__label">{slot.label}</dt>
          <dd class="tv-proof__value tv-proof__value--live">{slot.value}</dd>
        </div>
      {/each}
    </dl>
    <p class="tv-proof__footnote">
      <strong class="tv-proof__label-tag">{summary.label}</strong> run on {summary.date}, {summary.host}. One machine,
      not a production or cross-hardware claim. Wins, ties and losses are all in the report.
      {build}
    </p>
    {#if summary.ceiling}<p class="tv-proof__footnote tv-proof__footnote--ceiling">{summary.ceiling}</p>{/if}
    <div class="tv-proof__action">
      <Button label="Read the benchmark report" href={reportHref} variant="ghost" icon="arrow-right" />
    </div>
  {:else}
    <dl class="tv-proof__grid">
      {#each metrics as metric (metric.label)}
        <div class="tv-proof__slot">
          <dt class="tv-proof__label">{metric.label}</dt>
          <dd class="tv-proof__value" data-pending="true">—</dd>
          <dd class="tv-proof__state">First benchmark pending</dd>
        </div>
      {/each}
    </dl>
    <p class="tv-proof__footnote">
      No performance number is claimed until the first benchmark run publishes —
      slots fill with real measurements only.
    </p>
  {/if}
</section>

<style>
  /* LP3-10: warm-white editorial paper, full bleed. The semantic tokens are
     re-pointed here, so everything inside follows without new colour rules. */
  .tv-proof {
    --tv-text-primary: var(--tv-editorial-text);
    --tv-text-muted: var(--tv-editorial-muted);
    --tv-border-panel: var(--tv-editorial-border);
    --tv-border-panel-strong: var(--tv-editorial-border);
    --tv-border-glass: var(--tv-editorial-border);
    --tv-surface-glass: var(--tv-editorial-border);
    --tv-accent-secondary: var(--tv-editorial-text);
    --tv-accent-orange-light: var(--tv-editorial-accent);
    --tv-action-primary: var(--tv-editorial-accent);
    --tv-focus-ring: var(--tv-editorial-text);
    padding-top: var(--tv-space-section);
    padding-bottom: var(--tv-space-section);
    background: var(--tv-surface-editorial);
    box-shadow: 0 0 0 100vmax var(--tv-surface-editorial);
    clip-path: inset(0 -100vmax);
    color: var(--tv-editorial-text);
  }

  /* one bar pair per test */
  .tv-proof__bars {
    --k: 0.5;
    display: grid;
    margin: var(--tv-space-8) 0 0;
    padding: 0;
    list-style: none;
    border-top: 1px solid var(--tv-border-panel-strong);
  }

  .tv-proof__bar {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-2);
    padding: var(--tv-space-4) 0;
    border-bottom: 1px solid var(--tv-border-panel);
  }

  .tv-proof__bar-title {
    color: var(--tv-text-primary);
    font-size: var(--tv-size-ui);
    font-weight: var(--tv-weight-semibold);
  }

  .tv-proof__bar-lines {
    display: grid;
    gap: var(--tv-space-2);
  }

  .tv-proof__line {
    display: flex;
    align-items: center;
    gap: var(--tv-space-3);
    min-width: 0;
  }

  /* The longer bar of a pair takes --k of the line, leaving room for its figure
     beside it: the share stays exact, only the scale changes with the width. */
  .tv-proof__fill {
    flex: none;
    width: calc(var(--share) * var(--k, 0.5) * 1%);
    height: 10px;
    min-width: 2px;
    border-radius: 999px;
  }

  .tv-proof__fill--engine {
    background: var(--tv-action-primary);
  }

  .tv-proof__fill--rival {
    background: var(--tv-text-muted);
    opacity: 0.55;
  }

  .tv-proof__figure {
    color: var(--tv-text-primary);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-sm);
    white-space: nowrap;
  }

  .tv-proof__figure--rival {
    min-width: 0;
    color: var(--tv-text-muted);
    white-space: normal;
  }

  .tv-proof__multiple {
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-sm);
    color: var(--tv-accent-secondary);
  }

  .tv-proof__bar[data-outcome="tie"] .tv-proof__multiple {
    color: var(--tv-text-muted);
  }

  .tv-proof__bar[data-outcome="loss"] .tv-proof__multiple {
    color: var(--tv-accent-orange-light);
  }

  .tv-proof__scale {
    margin: var(--tv-space-3) 0 var(--tv-space-8);
    color: var(--tv-text-muted);
    font-size: var(--tv-size-sm);
  }

  @media (min-width: 900px) {
    .tv-proof__bars {
      --k: 0.86;
    }

    .tv-proof__bar {
      grid-template-columns: minmax(0, 15rem) minmax(0, 1fr) 11rem;
      align-items: center;
      gap: var(--tv-space-6);
    }

    .tv-proof__multiple {
      text-align: right;
    }
  }

  .tv-proof__grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-8);
    margin: var(--tv-space-8) 0 0;
  }

  .tv-proof__slot {
    padding-top: var(--tv-space-4);
    border-top: 1px solid var(--tv-border-panel-strong);
  }

  .tv-proof__label {
    color: var(--tv-text-muted);
    font-size: var(--tv-size-sm);
  }

  .tv-proof__value {
    margin: var(--tv-space-2) 0 0;
    color: var(--tv-text-muted);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-h1);
    line-height: 1.2;
  }

  /* an empty ruler: ticks with nothing plotted */
  .tv-proof__value::after {
    content: "";
    display: block;
    height: 10px;
    margin-top: var(--tv-space-2);
    background: repeating-linear-gradient(
      to right,
      var(--tv-border-panel-strong) 0 1px,
      transparent 1px 12px
    );
  }

  .tv-proof__state {
    display: flex;
    align-items: center;
    gap: var(--tv-space-2);
    margin: var(--tv-space-3) 0 0;
    color: var(--tv-text-muted);
    font-size: var(--tv-size-sm);
  }

  .tv-proof__state::before {
    content: "";
    box-sizing: border-box;
    width: 9px;
    height: 9px;
    border: 1px solid currentColor;
    border-radius: 50%;
  }

  /* LP-18: the tally strip: one cell per comparison, in the order faster,
     level, slower */
  .tv-proof__tally {
    display: flex;
    gap: var(--tv-space-1);
    height: var(--tv-space-6);
  }

  .tv-proof__cell {
    box-sizing: border-box;
    flex: 1 1 0;
    min-width: 0;
    border: 1px solid var(--tv-border-panel-strong);
  }

  .tv-proof__cell:first-child {
    border-top-left-radius: var(--tv-radius-control);
    border-bottom-left-radius: var(--tv-radius-control);
  }

  .tv-proof__cell:last-child {
    border-top-right-radius: var(--tv-radius-control);
    border-bottom-right-radius: var(--tv-radius-control);
  }

  .tv-proof__cell[data-outcome="win"] {
    border-color: var(--tv-accent-secondary);
    background: var(--tv-accent-secondary);
  }

  .tv-proof__cell[data-outcome="tie"] {
    border-style: dashed;
    border-color: var(--tv-text-muted);
  }

  .tv-proof__cell[data-outcome="loss"] {
    border-color: var(--tv-accent-orange-light);
    background: repeating-linear-gradient(
      135deg,
      var(--tv-accent-orange-light) 0 3px,
      transparent 3px 6px
    );
  }

  .tv-proof__headline {
    margin: var(--tv-space-6) 0 0;
    max-width: 22ch;
    font-size: var(--tv-size-xl);
    font-weight: var(--tv-weight-semibold);
    letter-spacing: -0.035em;
    line-height: 1.05;
  }

  .tv-proof__value--live {
    color: var(--tv-text-primary);
  }

  .tv-proof__value--live::after {
    content: none;
  }

  /* the three counts are the strip's key: swatch, label, count on one line */
  .tv-proof__grid--key {
    gap: var(--tv-space-3);
  }

  .tv-proof__grid--key .tv-proof__slot {
    display: flex;
    align-items: baseline;
    gap: var(--tv-space-3);
    padding-top: var(--tv-space-3);
  }

  .tv-proof__grid--key .tv-proof__label::before {
    content: "";
    display: inline-block;
    box-sizing: border-box;
    width: 10px;
    height: 10px;
    margin-right: var(--tv-space-2);
    border: 1px solid var(--tv-border-panel-strong);
  }

  .tv-proof__slot[data-outcome="win"] .tv-proof__label::before {
    border-color: var(--tv-accent-secondary);
    background: var(--tv-accent-secondary);
  }

  .tv-proof__slot[data-outcome="tie"] .tv-proof__label::before {
    border-style: dashed;
    border-color: var(--tv-text-muted);
  }

  .tv-proof__slot[data-outcome="loss"] .tv-proof__label::before {
    border-color: var(--tv-accent-orange-light);
    background: var(--tv-accent-orange-light);
  }

  .tv-proof__grid--key .tv-proof__value {
    margin: 0 0 0 auto;
    font-size: var(--tv-size-h2);
    line-height: 1;
  }

  .tv-proof__label-tag {
    color: var(--tv-editorial-text);
    font-family: var(--tv-font-mono);
  }

  .tv-proof__action {
    margin-top: var(--tv-space-6);
  }

  .tv-proof__footnote--ceiling {
    margin-top: var(--tv-space-3);
  }

  .tv-proof__footnote {
    margin: var(--tv-space-8) 0 0;
    max-width: var(--tv-measure);
    color: var(--tv-text-muted);
    font-size: var(--tv-size-sm);
    line-height: var(--tv-leading-body);
  }

  @media (min-width: 768px) {
    .tv-proof__tally {
      height: var(--tv-space-8);
    }

    .tv-proof__grid {
      grid-template-columns: repeat(3, minmax(0, 1fr));
      gap: var(--tv-space-6);
    }
  }
</style>
