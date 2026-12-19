<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-21: technical results as charts. Per test and load, answers per second on a log
     axis (median bar, run min-max whisker, no-server ceilings dashed); then memory,
     start-up and size per contender. The exact figures sit in a collapsible table. -->
<script lang="ts">
  import {
    cellsFor, contenderName, fmtMb, fmtMs, fmtRps, footprintCharts, throughputChart, toneOf,
  } from "../../content/benchmark-derive";
  import { technical } from "../../content/benchmark-copy";
  import { ENGINE_ID, type BenchmarkReport } from "../../content/benchmark-report";
  import ChartBars from "../charts/ChartBars.svelte";
  import ChartLegend from "../charts/ChartLegend.svelte";

  let { report }: { report: BenchmarkReport } = $props();

  const levels = $derived([...report.protocol.concurrencies].sort((a, b) => a - b));
  const footprint = $derived(footprintCharts(report));
  const hasAuth = $derived(report.contenders.some((c) => toneOf(report, c.id) === "auth"));
</script>

<section class="tv-tech__block" aria-labelledby="tech-results">
  <h2 class="tv-section__title" id="tech-results">{technical.resultsTitle}</h2>
  <p class="tv-tech__stamp" data-stamp>
    <span class="tv-tech__label">{report.label}</span>
    <span>{report.date}</span>
    <span>{report.host.chip}, {report.host.cores} cores</span>
    <span>median of {report.protocol.runs} runs</span>
  </p>
  <p class="tv-tech__note">
    Answers per second for each test at each load. Bars are the median over the repeated runs and the whisker spans the
    slowest to the fastest run. The no-server ceilings run the model with no web layer, so they are 10 to 100 times
    faster than any server; the axis is logarithmic so both stay readable. A contender whose answers failed the check
    against the reference is not charted as a result.
  </p>
  <ChartLegend {hasAuth} />

  {#each report.workloads as w, i (w.id)}
    <article class="tv-tech__workload" data-workload={w.id}>
      <h3 class="tv-tech__workload-title">{w.title} <span class="tv-tech__mono">{w.route} · {w.model_id}</span></h3>
      <div class="tv-tech__charts">
        {#each levels as k (k)}
          <ChartBars uid="tp-{i}-{k}" data={throughputChart(report, w.id, k)} />
        {/each}
      </div>
    </article>
  {/each}

  <article class="tv-tech__workload" data-family="footprint">
    <h3 class="tv-tech__workload-title">Memory, start-up and size</h3>
    <p class="tv-tech__note">
      The engine row is the TorchScript build plus libtorch. The no-server runners report no memory and no start-up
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
        <table class="tv-tech__table">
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
                  <td class="tv-tech__mono">{fmtRps(c.median.rps)}</td>
                  <td class="tv-tech__mono">min {fmtRps(c.min_rps)} / max {fmtRps(c.max_rps)}</td>
                  <td class="tv-tech__mono">{fmtMs(c.median.p50_ms)}</td>
                  <td class="tv-tech__mono">{fmtMs(c.median.p95_ms)}</td>
                  <td class="tv-tech__mono">{fmtMs(c.median.p99_ms)}</td>
                  <td class="tv-tech__mono">{fmtMb(c.rss_peak_mb)}</td>
                  <td class="tv-tech__mono">{fmtMb(c.rss_idle_mb)}</td>
                  <td class="tv-tech__mono">{fmtMs(c.cold_start_ms)}</td>
                  <td class="tv-tech__mono">{fmtMb(c.artifact_mb)}</td>
                  <td class="tv-tech__mono">
                    {c.parity.verdict}
                    <span class="tv-tech__small">Δ {c.parity.max_abs_diff} · top-1 {c.parity.top1_agree}</span>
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
    max-width: 70ch;
    color: var(--tv-text-muted);
    font-size: var(--tv-size-label);
    line-height: 1.6;
  }

  .tv-tech__stamp {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tv-space-1) var(--tv-space-4);
    margin: var(--tv-space-3) 0 0;
    color: var(--tv-text-muted);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-label);
  }

  .tv-tech__label {
    color: var(--tv-action-primary);
    font-weight: var(--tv-weight-semibold);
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
    font-size: var(--tv-size-label);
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
    font-size: calc(var(--tv-size-body) * 1.25);
    font-weight: var(--tv-weight-semibold);
  }

  .tv-tech__workload-title .tv-tech__mono {
    color: var(--tv-text-muted);
    font-size: var(--tv-size-label);
    font-weight: var(--tv-weight-regular);
  }

  .tv-tech__scroll {
    overflow-x: auto;
    border: 1px solid var(--tv-border-panel-strong);
    border-radius: var(--tv-radius-panel);
  }

  .tv-tech__table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--tv-size-label);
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

  .tv-tech__mono {
    font-family: var(--tv-font-mono);
  }

  .tv-tech__small {
    display: block;
    color: var(--tv-text-muted);
    font-size: var(--tv-size-small);
  }

  @media (max-width: 599px) {
    .tv-tech__workload {
      padding: var(--tv-space-4);
    }
  }
</style>
