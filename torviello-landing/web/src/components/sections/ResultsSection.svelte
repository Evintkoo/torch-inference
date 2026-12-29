<!-- Copyright (c) 2026 Torviello. -->
<!-- TD-03 #performance on warm-white paper: the newest Neural Engine run, then two
     CPU tests, each pair on its own scale. Every figure and verdict comes from a
     benchmark report. -->
<script lang="ts">
  import { barsFor, fmtRps, type ProofBar, type ProofSummary } from "../../content/benchmark-derive";
  import { accelerator } from "../../content/accelerator";
  import { resultTests } from "../../content/home";
  import { links } from "../../content/site";
  import Heading from "@torviello/design/src/typography/Heading.svelte";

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
</script>

{#snippet row(test: string, engine: number, rival: number, rivalName: string, outcome: string)}
  <div class="tv-proof__row">
    <p class="tv-proof__test tv-type-title-sm">{test}</p>
    <div class="tv-proof__pair">
      <p>Torviello {fmtRps(engine)}</p>
      <span class="tv-proof__bar" style:width="{(100 * engine) / Math.max(engine, rival)}%"></span>
      <p>{rivalName} {fmtRps(rival)}</p>
      <span class="tv-proof__bar tv-proof__bar--rival" style:width="{(100 * rival) / Math.max(engine, rival)}%"></span>
    </div>
    <p class="tv-proof__verdict">{outcome}</p>
  </div>
{/snippet}


<section class="tv-band tv-proof" id="performance">
  <div class="tv-wrap">
    <Heading lines={["Same server. Different models"]} />
    {#if summary && bars.length > 0}
      <p class="tv-proof__lede">
        {#if accelerator.win}
          On the Neural Engine of the same Mac, Torviello {accelerator.version} answered {accelerator.times} times as many ResNet-18 requests as
          {accelerator.rivalName} with the same model.
        {/if}
      </p>
      <p class="tv-proof__meta tv-type-meta">
        LOCAL-ONLY · Neural Engine · Torviello {accelerator.version} download · Apple M4 · {accelerator.clients} concurrent requests · {accelerator.date}
      </p>
      {@render row("ResNet-18 on the Neural Engine", accelerator.engine, accelerator.rival, accelerator.rivalName, accelerator.win ? `${accelerator.times}×` : "No clear difference")}
      <p class="tv-proof__lede tv-proof__lede--next">{bars.map(sentence).join(" ")}</p>
      <p class="tv-proof__meta tv-type-meta">
        {summary.label} · CPU · TorchScript + libtorch · {summary.host} · {summary.barsConcurrency} concurrent requests · {summary.date}
      </p>
      {#each bars as bar (bar.workload)}
        {@render row(named(bar).name, bar.engine, bar.rival, bar.rivalName, verdict(bar))}
      {/each}
      <p class="tv-proof__meta tv-type-meta">Responses per second · each pair has its own scale</p>
      <p class="tv-proof__note">
        The CPU tests used the TorchScript source build of version {summary.version}. The Neural Engine is off until you turn it on, and works with ONNX image classifiers.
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

  .tv-proof__lede,
  .tv-proof__meta,
  .tv-proof__note {
    color: var(--tv-editorial-muted);
  }

  .tv-proof__meta {
    max-width: none;
    margin: var(--tv-space-8) 0 var(--tv-space-3);
  }

  .tv-proof__lede--next {
    margin-top: var(--tv-space-12);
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
