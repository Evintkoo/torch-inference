<!-- Copyright (c) 2026 Torviello. -->
<!-- TD-03 #performance on warm-white paper: two tests, each pair on its own
     scale. Every figure and verdict comes from the benchmark report. -->
<script lang="ts">
  import { barsFor, fmtRps, type ProofBar, type ProofSummary } from "../../content/benchmark-derive";
  import { resultTests } from "../../content/home";
  import { links } from "../../content/site";
  import SectionHead from "@torviello/design/src/ui/SectionHead.svelte";

  let { summary = null }: { summary?: ProofSummary | null } = $props();

  const bars = $derived(summary ? barsFor(summary, resultTests.map((t) => t.id)) : []);
  const named = (bar: ProofBar) => resultTests.find((t) => t.id === bar.workload)!;

  const times = (bar: ProofBar): string => (bar.engine / bar.rival).toFixed(1);
  const verdict = (bar: ProofBar): string =>
    bar.outcome === "win" ? `${times(bar)}×` : bar.outcome === "tie" ? "No clear difference" : bar.multiple;
  const sentence = (bar: ProofBar): string =>
    bar.outcome === "win"
      ? `On ${named(bar).inSentence}, Torviello served ${times(bar)} times as many responses per second as ${bar.rivalName}.`
      : bar.outcome === "tie"
        ? `On ${named(bar).inSentence} there was no clear difference from ${bar.rivalName}.`
        : `On ${named(bar).inSentence} Torviello was ${bar.multiple} than ${bar.rivalName}.`;
  const width = (bar: ProofBar, value: number): string => `${(100 * value) / Math.max(bar.engine, bar.rival)}%`;
</script>

<section class="tv-band tv-proof" id="performance">
  <div class="tv-wrap">
    <SectionHead eyebrow="Performance" lines={["Same server. Different models"]} />
    {#if summary && bars.length > 0}
      <p class="tv-proof__lede">{bars.map(sentence).join(" ")}</p>
      <p class="tv-proof__meta">
        {summary.label} · TorchScript + libtorch · {summary.host} · {summary.barsConcurrency} concurrent requests · {summary.date}
      </p>
      {#each bars as bar (bar.workload)}
        <div class="tv-proof__row">
          <p class="tv-proof__test">{named(bar).name}</p>
          <div class="tv-proof__pair">
            <p>Torviello {fmtRps(bar.engine)}</p>
            <span class="tv-proof__bar" style:width={width(bar, bar.engine)}></span>
            <p>{bar.rivalName} {fmtRps(bar.rival)}</p>
            <span class="tv-proof__bar tv-proof__bar--rival" style:width={width(bar, bar.rival)}></span>
          </div>
          <p class="tv-proof__verdict">{verdict(bar)}</p>
        </div>
      {/each}
      <p class="tv-proof__meta">Responses per second · each pair has its own scale</p>
      <p class="tv-proof__note">
        These local tests used the TorchScript source build. The ONNX download needs separate testing.
        {#if summary.ceiling}{summary.ceiling}{/if}
      </p>
    {:else}
      <p class="tv-proof__lede">No performance figure is shown without a benchmark report.</p>
    {/if}
    <a class="tv-proof__report" href={links.benchmark}>Read the full report</a>
  </div>
</section>

<style>
  .tv-proof {
    background: var(--tv-surface-editorial);
    color: var(--tv-editorial-text);
    border-bottom: 0;
  }

  .tv-proof :global(.tv-head) {
    max-width: none;
  }

  .tv-proof :global(.tv-eyebrow),
  .tv-proof__lede,
  .tv-proof__meta,
  .tv-proof__note {
    color: var(--tv-editorial-muted);
  }

  .tv-proof__meta {
    margin: var(--tv-space-8) 0 var(--tv-space-3);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-xs);
    text-transform: uppercase;
  }

  .tv-proof__row {
    display: grid;
    grid-template-columns: 30% 50% 20%;
    align-items: center;
    padding: var(--tv-space-6) 0;
    border-top: 1px solid var(--tv-editorial-border);
  }

  .tv-proof__row p {
    margin: 0;
  }

  .tv-proof__test {
    font-size: var(--tv-size-lg);
    font-weight: var(--tv-weight-medium);
  }

  .tv-proof__pair p {
    font-size: var(--tv-size-sm);
    font-variant-numeric: tabular-nums;
  }

  .tv-proof__bar {
    display: block;
    height: 8px;
    margin: var(--tv-space-1) 0 var(--tv-space-3);
    border-radius: 2px;
    background: var(--tv-action-primary);
  }

  .tv-proof__bar--rival {
    background: var(--tv-editorial-muted);
  }

  .tv-proof__verdict {
    text-align: right;
    font-size: var(--tv-size-md);
    font-weight: var(--tv-weight-medium);
  }

  .tv-proof__report {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    margin-top: var(--tv-space-4);
    color: var(--tv-editorial-text);
  }

  @media (max-width: 780px) {
    .tv-proof__row {
      grid-template-columns: 1fr auto;
      gap: var(--tv-space-3);
    }

    .tv-proof__pair {
      grid-area: 2 / 1 / 3 / 3;
    }
  }
</style>
