<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-17, LP-21: latency as a chart (engine p99 against the fastest rival), the
     statistical verdicts in a collapsible table, fault-injection results, reproduction
     and limits. A fault that did not trip is shown as a failed proof. -->
<script lang="ts">
  import { concurrencyWords, contenderName, fmtMs, fmtRps, outcomeOf } from "../../content/benchmark-derive";
  import { technical } from "../../content/benchmark-copy";
  import type { BenchmarkReport } from "../../content/benchmark-report";
  import { latencyChart } from "../../content/benchmark-derive";
  import ChartBars from "../charts/ChartBars.svelte";
  import ChartLegend from "../charts/ChartLegend.svelte";
  import OutcomeBadge from "@torviello/design/src/ui/atoms/OutcomeBadge.svelte";

  let { report, sha256 }: { report: BenchmarkReport; sha256: string } = $props();

  const title = (id: string): string => report.workloads.find((w) => w.id === id)?.title ?? id;
  const source = $derived(`torviello-bench/evaluations/reports/${report.date}-competitive-cpu/results.json`);
</script>

<section class="tv-tech__block" aria-labelledby="tech-stats">
  <h2 class="tv-section__title" id="tech-stats">{technical.statsTitle}</h2>
  <p class="tv-tech__note tv-size-sm tv-leading-1_6">{technical.statsNote}</p>
  <p class="tv-tech__note tv-size-sm tv-leading-1_6" data-run-summary>Run summary: {report.summary.headline_plain}</p>
  <div class="tv-tech__latency">
    <ChartLegend hasWhisker={false} hasCeiling={false} />
    <ChartBars uid="latency" data={latencyChart(report)} />
  </div>
  <details class="tv-tech__details">
    <summary>Show the exact numbers</summary>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (keyboard-scrollable region) -->
  <div class="tv-tech__scroll" role="region" aria-label="Verdicts table" tabindex="0">
    <table class="tv-tech__table tv-size-sm">
      <caption>Engine against the fastest comparable rival, per workload and concurrency</caption>
      <thead>
        <tr>
          <th scope="col">Workload</th><th scope="col">Conc.</th><th scope="col">Fastest rival</th>
          <th scope="col">Engine rps</th><th scope="col">Rival rps</th><th scope="col">Ratio</th>
          <th scope="col">p (one-sided)</th><th scope="col">Engine p99</th><th scope="col">Rival p99</th><th scope="col">Outcome</th>
        </tr>
      </thead>
      <tbody>
        {#each report.verdicts as v (v.workload + v.concurrency)}
          <tr class="tv-tech__verdict">
            <th scope="row">{title(v.workload)}</th>
            <td>{v.concurrency}</td>
            <td>{contenderName(report, v.fastest_rival)}</td>
            <td class="tv-tech__mono tv-mono">{fmtRps(v.engine_rps)}</td>
            <td class="tv-tech__mono tv-mono">{fmtRps(v.rival_rps)}</td>
            <td class="tv-tech__mono tv-mono">{v.ratio.toFixed(2)}</td>
            <td class="tv-tech__mono tv-mono">{v.p_value < 0.001 ? "<0.001" : v.p_value.toFixed(3)}</td>
            <td class="tv-tech__mono tv-mono">{fmtMs(v.engine_p99_ms)}</td>
            <td class="tv-tech__mono tv-mono">{fmtMs(v.rival_p99_ms)}</td>
            <td><OutcomeBadge outcome={outcomeOf(v)} /></td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
  </details>
  <p class="tv-tech__note tv-size-sm tv-leading-1_6">
    {report.summary.cells_beat} of {report.summary.cells_total} cells carry a beat flag. Concurrency
    levels read as: {report.protocol.concurrencies.map(concurrencyWords).join("; ")}.
  </p>

  <h2 class="tv-tech__h2 tv-size-h2 tv-semibold tv-tracking-0_02" id="tech-faults">{technical.faultsTitle}</h2>
  <p class="tv-tech__note tv-size-sm tv-leading-1_6">{technical.faultsNote}</p>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (keyboard-scrollable region) -->
  <div class="tv-tech__scroll" role="region" aria-labelledby="tech-faults" tabindex="0">
    <table class="tv-tech__table tv-size-sm">
      <thead>
        <tr><th scope="col">Id</th><th scope="col">Edit (one input)</th><th scope="col">Expected</th><th scope="col">Observed</th><th scope="col">Result</th></tr>
      </thead>
      <tbody>
        {#each report.faults as f (f.id)}
          <tr class="tv-tech__fault" data-tripped={f.tripped}>
            <th scope="row" class="tv-tech__mono tv-mono">{f.id}</th>
            <td>{f.edit}</td><td>{f.expected}</td><td>{f.observed}</td>
            <td class="tv-tech__result tv-semibold">{f.tripped ? "tripped" : "NOT TRIPPED"}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>

  <h2 class="tv-tech__h2 tv-size-h2 tv-semibold tv-tracking-0_02" id="tech-repro">{technical.reproduceTitle}</h2>
  <dl class="tv-tech__dl">
    <div><dt>Source of truth</dt><dd>{source}</dd></div>
    <div><dt>Schema</dt><dd>{report.schema}</dd></div>
    <div><dt>sha256 of the file shown</dt><dd>{sha256}</dd></div>
    <div><dt>Label</dt><dd>{report.label}</dd></div>
  </dl>
  <p class="tv-tech__note tv-size-sm tv-leading-1_6">
    The page is built from that file only. To rebuild it from a results file, run
    <code>bun run scripts/sync-benchmark.ts &lt;results.json&gt;</code> in <code>torviello-landing/web</code>
    (it validates the file and records the hash above), then <code>bun run build</code>. The build refuses missing
    or invalid data.
  </p>

  <h2 class="tv-tech__h2 tv-size-h2 tv-semibold tv-tracking-0_02" id="tech-limits">{technical.limitsTitle}</h2>
  <ul class="tv-tech__list tv-leading-1_7">
    {#each report.summary.limits as line (line)}<li>{line}</li>{/each}
    <li>Label {report.label}: one host, one date ({report.date}). No cross-hardware or production claim.</li>
  </ul>
</section>

<style>
  .tv-tech__block {
    min-width: 0;
  }

  .tv-tech__h2 {
    margin: var(--tv-space-12) 0 0;
  }

  .tv-tech__note {
    margin: var(--tv-space-3) 0 var(--tv-space-4);
    max-width: var(--tv-measure);
    color: var(--tv-text-muted);
  }

  .tv-tech__note code {
    font-family: var(--tv-font-mono);
    color: var(--tv-text-primary);
    overflow-wrap: anywhere;
  }

  /* LP-19: no bullet markers; each limit is a ruled row. */
  .tv-tech__list {
    margin: var(--tv-space-3) 0 0;
    padding: 0;
    list-style: none;
    color: var(--tv-text-muted);
    border-top: 1px solid var(--tv-border-panel-strong);
  }

  .tv-tech__list li {
    padding: var(--tv-space-3) 0;
    border-bottom: 1px solid var(--tv-border-panel);
  }

  .tv-tech__latency {
    display: grid;
    gap: var(--tv-space-6);
    margin: var(--tv-space-6) 0;
    padding: var(--tv-space-6);
    border: 1px solid var(--tv-border-panel-strong);
    border-radius: var(--tv-radius-card);
    background: var(--tv-surface-card);
  }

  .tv-tech__latency :global(.tv-legend) {
    margin-top: 0;
  }

  .tv-tech__details {
    margin: var(--tv-space-4) 0;
  }

  .tv-tech__details summary {
    margin-bottom: var(--tv-space-4);
    cursor: pointer;
    color: var(--tv-accent-secondary);
    font-size: var(--tv-size-sm);
  }

  @media (max-width: 599px) {
    .tv-tech__latency {
      padding: var(--tv-space-4);
    }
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
  }

  .tv-tech__table thead th {
    color: var(--tv-text-muted);
    font-weight: var(--tv-weight-semibold);
    white-space: nowrap;
  }

  .tv-tech__verdict td,
  .tv-tech__verdict th {
    white-space: nowrap;
  }

  .tv-tech__fault[data-tripped="false"] .tv-tech__result {
    color: var(--tv-accent-orange-light);
    text-decoration: underline;
  }

  .tv-tech__dl {
    display: grid;
    margin: var(--tv-space-3) 0 0;
  }

  .tv-tech__dl > div {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-1);
    padding: var(--tv-space-2) 0;
    border-bottom: 1px solid var(--tv-border-panel);
    font-size: var(--tv-size-sm);
  }

  .tv-tech__dl dt {
    color: var(--tv-text-muted);
  }

  .tv-tech__dl dd {
    margin: 0;
    font-family: var(--tv-font-mono);
    overflow-wrap: anywhere;
  }

  @media (min-width: 768px) {
    .tv-tech__dl > div {
      grid-template-columns: 14rem minmax(0, 1fr);
    }
  }
</style>
