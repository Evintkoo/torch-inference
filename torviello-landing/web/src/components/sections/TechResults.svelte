<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-21, LP-25: each test tells one story. A headline from the verdict, the servers
     on a linear axis from zero, and the model-only limit apart from the rivals. Then
     memory, start-up and size. The exact figures sit in a collapsible table. -->
<script lang="ts">
  import ShareMeter from "@torviello/design/src/ui/molecules/ShareMeter.svelte";
  import { accelerator } from "../../content/accelerator";
  import { chapters, openingWords } from "../../content/benchmark-chapters";
  import { cellsFor, contenderName, fmtMb, fmtMs, fmtRps, footprintCharts } from "../../content/benchmark-derive";
  import { technical } from "../../content/benchmark-copy";
  import { ENGINE_ID, type BenchmarkReport } from "../../content/benchmark-report";
  import ChartBars from "../charts/ChartBars.svelte";
  import ChartLegend from "../charts/ChartLegend.svelte";

  let { report }: { report: BenchmarkReport } = $props();

  const levels = $derived([...report.protocol.concurrencies].sort((a, b) => a - b));
  const story = $derived(chapters(report));
  const footprint = $derived(footprintCharts(report));
</script>

<section class="tv-tech__block" aria-labelledby="tech-results">
  <h2 class="tv-section__title" id="tech-results">{technical.resultsTitle}</h2>
  <p class="tv-tech__opening tv-size-md tv-leading-1_5" data-opening>{openingWords(story)}</p>
  <p class="tv-tech__stamp tv-mono tv-size-sm" data-stamp>
    <span class="tv-tech__label tv-semibold">{report.label}</span>
    <span>{report.date}</span>
    <span>{report.host.chip}, {report.host.cores} cores</span>
    <span>median of {report.protocol.runs} runs</span>
  </p>
  <ChartLegend hasCeiling={false} />

  {#each story as c, i (c.id)}
    <article class="tv-tech__workload tv-tech__chapter" data-workload={c.id} data-heavy={c.heavy}>
      <div class="tv-tech__story">
        <p class="tv-tech__test tv-size-sm"><span class="tv-semibold">{c.title}</span> <span class="tv-tech__mono tv-mono">{c.route} · {c.model}</span></p>
        <h3 class="tv-tech__headline tv-size-h2 tv-semibold tv-tracking-0_03 tv-leading-1_05">{c.headline}</h3>
        <p class="tv-tech__note">{c.lead}</p>
        {#if c.million}<p class="tv-tech__million">{c.million}</p>{/if}
        {#if c.limit}
          <ShareMeter
            title="How close to the limit?"
            limit="The limit is the model alone, {c.limit.alone} answers per second. It takes no web requests, so it is a ceiling and not a rival."
            shares={c.limit.shares}
          />
        {/if}
        {#if c.weight}<p class="tv-tech__note tv-size-sm" data-weight>{c.weight}</p>{/if}
        {#if c.login}<p class="tv-tech__note tv-size-sm">{c.login}</p>{/if}
        {#if c.heavy && c.id === "classify-resnet18"}
          <p class="tv-tech__note tv-size-sm">
            <a class="tv-text-link" href="#tech-accelerator">Next: ResNet-18 on the Neural Engine, version {accelerator.version}</a>
          </p>
        {/if}
      </div>
      <ChartBars uid="tp-{i}" data={c.chart} />
    </article>
  {/each}

  <article class="tv-tech__workload" data-family="footprint">
    <h3 class="tv-tech__workload-title tv-size-md tv-semibold">Memory, start-up and size</h3>
    <p class="tv-tech__note tv-size-sm tv-leading-1_6">
      The engine row is the TorchScript build plus libtorch. The model-only rows report no memory and no start-up
      time, so they are left off those two charts rather than drawn as zero. Memory is the peak at the busiest load.
    </p>
    <div class="tv-tech__charts">
      {#each footprint as c, j (c.title)}
        <ChartBars uid="fp-{j}" data={c} />
      {/each}
    </div>
  </article>

  <details class="tv-tech__details">
    <summary>Show the exact numbers</summary>
    {#each report.workloads as w (w.id)}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex (keyboard-scrollable region) -->
      <div class="tv-tech__scroll" role="region" aria-label="{w.title} results table" tabindex="0">
        <table class="tv-tech__table tv-size-sm">
          <caption>{w.title}: medians over {report.protocol.runs} runs</caption>
          <thead>
            <tr>
              <th scope="col">Contender</th><th scope="col">Conc.</th><th scope="col">rps</th><th scope="col">Run spread</th>
              <th scope="col">p50</th><th scope="col">p95</th><th scope="col">p99</th><th scope="col">RSS peak</th>
              <th scope="col">RSS idle</th><th scope="col">Cold start</th><th scope="col">Artifact</th><th scope="col">Parity</th>
            </tr>
          </thead>
          <tbody>
            {#each levels as k (k)}
              {#each cellsFor(report, w.id, k) as c (c.contender)}
                <tr class="tv-tech__cell" data-engine={c.contender === ENGINE_ID ? "true" : "false"} data-parity={c.parity.verdict}>
                  <th scope="row">{contenderName(report, c.contender)}</th>
                  <td>{k}</td>
                  <td class="tv-tech__mono tv-mono">{fmtRps(c.median.rps)}</td>
                  <td class="tv-tech__mono tv-mono">min {fmtRps(c.min_rps)} / max {fmtRps(c.max_rps)}</td>
                  <td class="tv-tech__mono tv-mono">{fmtMs(c.median.p50_ms)}</td>
                  <td class="tv-tech__mono tv-mono">{fmtMs(c.median.p95_ms)}</td>
                  <td class="tv-tech__mono tv-mono">{fmtMs(c.median.p99_ms)}</td>
                  <td class="tv-tech__mono tv-mono">{fmtMb(c.rss_peak_mb)}</td>
                  <td class="tv-tech__mono tv-mono">{fmtMb(c.rss_idle_mb)}</td>
                  <td class="tv-tech__mono tv-mono">{fmtMs(c.cold_start_ms)}</td>
                  <td class="tv-tech__mono tv-mono">{fmtMb(c.artifact_mb)}</td>
                  <td class="tv-tech__mono tv-mono">
                    {c.parity.verdict}
                    <span class="tv-tech__small tv-size-xs">Δ {c.parity.max_abs_diff} · top-1 {c.parity.top1_agree}</span>
                  </td>
                </tr>
              {/each}
            {/each}
          </tbody>
        </table>
      </div>
    {/each}
  </details>
</section>

<style>
  .tv-tech__block {
    min-width: 0;
  }

  .tv-tech__note {
    margin: var(--tv-space-3) 0 0;
    max-width: var(--tv-measure);
    color: var(--tv-text-muted);
  }

  .tv-tech__opening {
    margin: var(--tv-space-4) 0 0;
    max-width: var(--tv-measure);
  }

  .tv-tech__chapter {
    display: grid;
    gap: var(--tv-space-8) var(--tv-space-12);
  }

  .tv-tech__story {
    display: grid;
    align-content: start;
    gap: var(--tv-space-4);
    min-width: 0;
  }

  .tv-tech__story p {
    margin: 0;
  }

  .tv-tech__headline {
    margin: 0;
    text-wrap: balance;
  }

  .tv-tech__million {
    max-width: var(--tv-measure);
  }

  .tv-tech__test .tv-tech__mono {
    display: block;
    color: var(--tv-text-muted);
  }

  @media (min-width: 1100px) {
    .tv-tech__chapter {
      grid-template-columns: minmax(0, 5fr) minmax(620px, 7fr);
    }
  }

  .tv-tech__stamp {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tv-space-1) var(--tv-space-4);
    margin: var(--tv-space-3) 0 0;
    color: var(--tv-text-muted);
  }

  .tv-tech__label {
    color: var(--tv-action-primary);
  }

  .tv-tech__charts {
    display: grid;
    gap: var(--tv-space-12);
    min-width: 0;
  }

  .tv-tech__details {
    margin-top: var(--tv-space-8);
  }

  .tv-tech__details summary {
    cursor: pointer;
    color: var(--tv-accent-secondary);
    font-size: var(--tv-size-sm);
  }

  .tv-tech__details .tv-tech__scroll {
    margin-top: var(--tv-space-4);
  }

  .tv-tech__workload {
    min-width: 0;
    margin-top: var(--tv-space-8);
    padding: var(--tv-space-6);
    border: 1px solid var(--tv-border-panel-strong);
    border-radius: var(--tv-radius-card);
    background: var(--tv-surface-card);
  }

  .tv-tech__workload-title {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--tv-space-1) var(--tv-space-4);
    margin: 0 0 var(--tv-space-4);
  }

  .tv-tech__scroll {
    overflow-x: auto;
    border: 1px solid var(--tv-border-panel-strong);
    border-radius: var(--tv-radius-panel);
  }

  .tv-tech__table {
    width: 100%;
    border-collapse: collapse;
  }

  .tv-tech__table caption {
    padding: var(--tv-space-3);
    color: var(--tv-text-muted);
    text-align: left;
  }

  .tv-tech__table th,
  .tv-tech__table td {
    padding: var(--tv-space-2) var(--tv-space-3);
    border-top: 1px solid var(--tv-border-panel);
    text-align: left;
    vertical-align: top;
    white-space: nowrap;
  }

  .tv-tech__table thead th {
    color: var(--tv-text-muted);
    font-weight: var(--tv-weight-semibold);
  }

  .tv-tech__cell[data-engine="true"] th {
    color: var(--tv-action-primary);
  }

  .tv-tech__cell[data-parity="reject"] {
    background: var(--tv-surface-glass);
    font-style: italic;
  }

  .tv-tech__small {
    display: block;
    color: var(--tv-text-muted);
  }

  @media (max-width: 599px) {
    .tv-tech__workload {
      padding: var(--tv-space-4);
    }
  }
</style>
