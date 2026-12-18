<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-17: technical results. Per workload: a grouped-bar figure (zero
     baseline, run min-max whiskers, parity-rejected rows hatched) plus the full
     table (the figure's text alternative): rps, spread, p50/p95/p99, memory,
     cold start, artifact size and the parity verdict. -->
<script lang="ts">
  import { cellsFor, concurrencyWords, contenderName, fmtMb, fmtMs, fmtRps } from "../../content/benchmark-derive";
  import { technical } from "../../content/benchmark-copy";
  import { ENGINE_ID, type BenchmarkReport } from "../../content/benchmark-report";
  import BarCompare, { type BarGroup } from "../ui/BarCompare.svelte";

  let { report }: { report: BenchmarkReport } = $props();

  function groups(workload: string): BarGroup[] {
    return report.protocol.concurrencies.map((k) => ({
      heading: concurrencyWords(k),
      rows: cellsFor(report, workload, k).map((c) => ({
        id: c.contender,
        label: contenderName(report, c.contender),
        value: c.median.rps,
        text: `${fmtRps(c.median.rps)} rps`,
        tone: c.parity.verdict === "reject" ? ("withheld" as const) : c.contender === ENGINE_ID ? ("engine" as const) : ("rival" as const),
        lo: c.min_rps,
        hi: c.max_rps,
        note: c.parity.verdict === "reject" ? "parity rejected: not ranked" : undefined,
      })),
    }));
  }
</script>

<section class="tv-tech__block" aria-labelledby="tech-results">
  <h2 class="tv-section__title" id="tech-results">{technical.resultsTitle}</h2>
  <p class="tv-tech__note">{technical.resultsNote}</p>
  {#each report.workloads as w, i (w.id)}
    <article class="tv-tech__workload">
      <h3 class="tv-tech__workload-title">{w.title} <span class="tv-tech__mono">{w.route} · {w.model_id}</span></h3>
      <BarCompare
        uid="tech-{i}"
        title="Median requests per second by concurrency"
        description="Bars start at zero. The whisker spans the slowest to fastest run. Hatched bars failed the parity check."
        groups={groups(w.id)}
      />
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
            {#each report.protocol.concurrencies as k (k)}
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
    </article>
  {/each}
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
    margin-top: var(--tv-space-6);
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
</style>
