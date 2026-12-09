<!-- Copyright (c) 2026 Torviello. -->
<!-- Landing redesign (ticket 0041, LP-04): the proof band. Without benchmark
     data, three metric slots stay an em-dash marked data-pending and the
     footnote says so (no claimed numbers). With benchmark data (LP-17) the
     band shows the derived headline, the faster/level/slower counts, the
     LOCAL-ONLY label and a link to the report page. Ticket 0071 (LP-18):
     the counts are drawn as a tally strip, one cell per test, attached to
     the photograph's lower edge; the three counts are its key. -->
<script lang="ts">
  import type { ProofSummary } from "../../content/benchmark-derive";
  import type { Picture as PictureData, ProofMetric } from "../../content/types";
  import Button from "../ui/Button.svelte";
  import Picture from "../ui/Picture.svelte";

  interface Props {
    metrics: readonly ProofMetric[];
    picture: PictureData;
    /** Present only when the build carries benchmark data. */
    summary?: ProofSummary | null;
    /** Relative link to the report page. */
    reportHref?: string;
  }

  let { metrics, picture, summary = null, reportHref = "./benchmark/" }: Props = $props();
</script>

<section class="tv-proof" aria-labelledby="tv-proof-title">
  <h2 class="tv-section__title" id="tv-proof-title">Numbers, not claims.</h2>
  <figure class="tv-proof__visual" class:tv-proof__visual--tallied={summary !== null}>
    <Picture {picture} sizes="(min-width: 1200px) 1200px, 100vw" />
  </figure>
  {#if summary}
    <div class="tv-proof__tally" aria-hidden="true">
      {#each summary.outcomes as outcome, index (index)}
        <span class="tv-proof__cell" data-outcome={outcome}></span>
      {/each}
    </div>
    <p class="tv-proof__headline">{summary.headline}</p>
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
    </p>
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

  /* LP-16: a graded licensed photograph in a reserved aspect-ratio slot */
  .tv-proof__visual {
    aspect-ratio: 2 / 1;
    margin: var(--tv-space-8) 0 0;
    overflow: hidden;
    border: 1px solid var(--tv-border-panel);
    border-radius: var(--tv-radius-card);
    background: var(--tv-surface-canvas);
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
    font-size: var(--tv-size-label);
  }

  .tv-proof__value {
    margin: var(--tv-space-2) 0 0;
    color: var(--tv-text-muted);
    font-family: var(--tv-font-mono);
    font-size: clamp(44px, 5vw, 64px);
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
    font-size: var(--tv-size-label);
  }

  .tv-proof__state::before {
    content: "";
    box-sizing: border-box;
    width: 9px;
    height: 9px;
    border: 1px solid currentColor;
    border-radius: 50%;
  }

  /* LP-18: the tally strip closes the photograph like a readout under a
     screen: one cell per test, in the order faster, level, slower */
  .tv-proof__visual--tallied {
    border-bottom: 0;
    border-radius: var(--tv-radius-card) var(--tv-radius-card) 0 0;
  }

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
    border-bottom-left-radius: var(--tv-radius-control);
  }

  .tv-proof__cell:last-child {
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
    margin: var(--tv-space-8) 0 0;
    max-width: 22ch;
    font-size: clamp(28px, 4.4vw, 56px);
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
    font-size: var(--tv-size-heading);
    line-height: 1;
  }

  .tv-proof__label-tag {
    color: var(--tv-action-primary);
    font-family: var(--tv-font-mono);
  }

  .tv-proof__action {
    margin-top: var(--tv-space-6);
  }

  .tv-proof__footnote {
    margin: var(--tv-space-8) 0 0;
    max-width: 60ch;
    color: var(--tv-text-muted);
    font-size: var(--tv-size-label);
    line-height: 1.6;
  }

  @media (min-width: 768px) {
    .tv-proof__visual {
      aspect-ratio: 3 / 1;
    }

    .tv-proof__visual--tallied {
      aspect-ratio: 4 / 1;
    }

    .tv-proof__tally {
      height: var(--tv-space-8);
    }


    .tv-proof__grid {
      grid-template-columns: repeat(3, minmax(0, 1fr));
      gap: var(--tv-space-6);
    }
  }
</style>
