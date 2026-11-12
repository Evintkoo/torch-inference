<!-- Copyright (c) 2026 Torviello. -->
<!-- Landing redesign (ticket 0041, LP-04): the proof band. Three metric slots
     rendered as a definition list; every value stays an em-dash marked
     data-pending until a real benchmark run publishes, and the footnote says
     so. ED rule: no claimed performance numbers. -->
<script lang="ts">
  import type { Picture as PictureData, ProofMetric } from "../../content/types";
  import Picture from "../ui/Picture.svelte";

  let { metrics, picture }: { metrics: readonly ProofMetric[]; picture: PictureData } = $props();
</script>

<section class="tv-proof" aria-labelledby="tv-proof-title">
  <h2 class="tv-section__title" id="tv-proof-title">Numbers, not claims.</h2>
  <figure class="tv-proof__visual">
    <Picture {picture} sizes="(min-width: 1200px) 1200px, 100vw" />
  </figure>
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


    .tv-proof__grid {
      grid-template-columns: repeat(3, minmax(0, 1fr));
      gap: var(--tv-space-6);
    }
  }
</style>
