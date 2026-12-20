<!-- Copyright (c) 2026 Torviello. -->
<!-- Ticket 0052 (LP-05 superseded): three audience rows as a typographic
     list, one action each. LP-20: no photograph. Each row carries a mark that
     states a measurement from the benchmark report (the proof band's bar pair,
     or the multiple per test) with its test, unit and LOCAL-ONLY label; without
     benchmark data the row is text only. -->
<script lang="ts">
  import { barsFor, fmtRps, type ProofSummary } from "../../content/benchmark-derive";
  import type { Audience } from "../../content/types";
  import Button from "../ui/Button.svelte";

  interface Props {
    rows: readonly Audience[];
    /** Present only when the build carries benchmark data. */
    summary?: ProofSummary | null;
  }

  let { rows, summary = null }: Props = $props();

  /** Bar length as a share of the longer figure in the pair. */
  const share = (value: number, other: number): number => (Math.max(value, other) === 0 ? 0 : (value / Math.max(value, other)) * 100);
  const barsOf = (row: Audience) => (summary ? barsFor(summary, row.mark.workloads) : []);
</script>

<section id="use-cases" class="tv-audiences" aria-labelledby="tv-audiences-title">
  <h2 class="tv-section__title" id="tv-audiences-title">Start where you are.</h2>
  <ul class="tv-audiences__list">
    {#each rows as row (row.name)}
      {@const bars = barsOf(row)}
      <li class="tv-audience" data-mark={bars.length > 0 ? row.mark.form : "none"}>
        <div class="tv-audience__text">
          <p class="tv-audience__name">{row.name}</p>
          <p class="tv-audience__statement">{row.statement}</p>
          <p class="tv-audience__body">{row.body}</p>
        </div>
        {#if summary && bars.length > 0}
          <figure class="tv-mark">
            {#each bars as bar (bar.workload)}
              {#if row.mark.form === "pair"}
                <div class="tv-mark__pair">
                  <p class="tv-mark__title">{bar.title}</p>
                  <p class="tv-mark__line">
                    <span class="tv-mark__fill tv-mark__fill--engine" style:--share={share(bar.engine, bar.rival)}></span>
                    <span class="tv-mark__figure">{fmtRps(bar.engine)}</span>
                  </p>
                  <p class="tv-mark__line">
                    <span class="tv-mark__fill tv-mark__fill--rival" style:--share={share(bar.rival, bar.engine)}></span>
                    <span class="tv-mark__figure tv-mark__figure--rival">{fmtRps(bar.rival)} · {bar.rivalName}</span>
                  </p>
                </div>
              {:else}
                <div class="tv-mark__multiple" data-outcome={bar.outcome}>
                  <p class="tv-mark__title">{bar.title}</p>
                  <p class="tv-mark__figure tv-mark__figure--multiple">{bar.multiple}</p>
                </div>
              {/if}
            {/each}
            <figcaption class="tv-mark__caption">
              {row.mark.form === "pair"
                ? "Orange: Torviello engine. Grey: the fastest rival server. Answers per second,"
                : "The engine against the fastest rival server in each test,"}
              {summary.barsConcurrency} requests at once.
              <strong class="tv-mark__tag">{summary.label}</strong>
            </figcaption>
          </figure>
        {/if}
        <Button variant="ghost" {...row.action} />
      </li>
    {/each}
  </ul>
</section>

<style>
  .tv-audiences__list {
    margin: var(--tv-space-8) 0 0;
    padding: 0;
    list-style: none;
    border-top: 1px solid var(--tv-border-panel-strong);
  }

  .tv-audience {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-4);
    align-items: start;
    padding: var(--tv-space-8) 0;
    border-bottom: 1px solid var(--tv-border-panel);
  }

  /* LP-20: the mark, drawn in the proof band's bar style */
  .tv-mark {
    --k: 0.5;
    display: grid;
    gap: var(--tv-space-4);
    margin: 0;
    padding-top: var(--tv-space-3);
    border-top: 1px solid var(--tv-border-panel-strong);
  }

  .tv-mark__pair,
  .tv-mark__multiple {
    display: grid;
    gap: var(--tv-space-2);
  }

  .tv-mark__title {
    margin: 0;
    color: var(--tv-text-primary);
    font-size: var(--tv-size-label);
    font-weight: var(--tv-weight-semibold);
  }

  .tv-mark__line {
    display: flex;
    align-items: center;
    gap: var(--tv-space-3);
    min-width: 0;
    margin: 0;
  }

  .tv-mark__fill {
    flex: none;
    width: calc(var(--share) * var(--k) * 1%);
    height: 10px;
    min-width: 2px;
    border-radius: 999px;
  }

  .tv-mark__fill--engine {
    background: var(--tv-action-primary);
  }

  .tv-mark__fill--rival {
    background: var(--tv-text-muted);
    opacity: 0.55;
  }

  .tv-mark__figure {
    margin: 0;
    color: var(--tv-text-primary);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-label);
    white-space: nowrap;
  }

  .tv-mark__figure--rival {
    min-width: 0;
    color: var(--tv-text-muted);
    white-space: normal;
  }

  .tv-mark__multiple {
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: baseline;
    padding-bottom: var(--tv-space-2);
    border-bottom: 1px solid var(--tv-border-panel);
  }

  .tv-mark__figure--multiple {
    color: var(--tv-accent-secondary);
    white-space: normal;
    text-align: right;
  }

  .tv-mark__multiple[data-outcome="tie"] .tv-mark__figure--multiple {
    color: var(--tv-text-muted);
  }

  .tv-mark__multiple[data-outcome="loss"] .tv-mark__figure--multiple {
    color: var(--tv-accent-orange-light);
  }

  .tv-mark__caption {
    color: var(--tv-text-muted);
    font-size: var(--tv-size-label);
    line-height: 1.5;
  }

  .tv-mark__tag {
    color: var(--tv-action-primary);
    font-family: var(--tv-font-mono);
  }

  .tv-audience__name {
    margin: 0 0 var(--tv-space-3);
    color: var(--tv-action-primary);
    font-size: var(--tv-size-label);
  }

  .tv-audience__statement {
    margin: 0 0 var(--tv-space-3);
    color: var(--tv-text-primary);
    font-size: clamp(28px, 3.6vw, 44px);
    font-weight: var(--tv-weight-semibold);
    letter-spacing: -0.035em;
    line-height: 1.05;
  }

  .tv-audience__body {
    margin: 0;
    max-width: 48ch;
    color: var(--tv-text-muted);
    line-height: 1.6;
  }

  .tv-audience :global(.tv-button) {
    justify-self: start;
  }

  @media (min-width: 900px) {
    .tv-audience :global(.tv-button) {
      justify-self: end;
    }
  }

  @media (min-width: 900px) {
    .tv-audience {
      grid-template-columns: minmax(0, 1fr) minmax(0, 22rem) 11.5rem;
      gap: var(--tv-space-8);
      align-items: center;
    }

    .tv-audience[data-mark="none"] {
      grid-template-columns: minmax(0, 1fr) 11.5rem;
    }

    .tv-mark {
      --k: 0.7;
    }
  }
</style>
