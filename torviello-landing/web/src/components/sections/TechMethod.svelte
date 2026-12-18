<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-17: technical method — host manifest, protocol, contenders with
     versions, workloads and models. Everything is read from the report. -->
<script lang="ts">
  import { technical } from "../../content/benchmark-copy";
  import type { BenchmarkReport } from "../../content/benchmark-report";

  let { report }: { report: BenchmarkReport } = $props();

  const host = $derived(report.host);
  const p = $derived(report.protocol);
  const hostRows = $derived<readonly (readonly [string, string])[]>([
    ["Chip", host.chip], ["Cores", String(host.cores)], ["OS", host.os],
    ["Memory", `${host.ram_gb} GB`], ["Power", host.power], ["Load (1 min) before", String(host.load1_before)],
  ]);
  const protocolRows = $derived<readonly (readonly [string, string])[]>([
    ["Runs per cell", String(p.runs)], ["Warm-up", `${p.warmup_s} s`], ["Measured window", `${p.measure_s} s`],
    ["Concurrency levels", p.concurrencies.join(", ")], ["Core budget per contender", String(p.budget_cores)],
    ["Precision", p.precision], ["Batch", String(p.batch)], ["Load generator", p.load_generator],
  ]);
</script>

<section class="tv-tech__block" aria-labelledby="tech-method">
  <h2 class="tv-section__title" id="tech-method">{technical.methodTitle}</h2>
  <div class="tv-tech__pair">
    <div>
      <h3 class="tv-tech__sub">Host manifest</h3>
      <dl class="tv-tech__dl">
        {#each hostRows as [k, v] (k)}<div><dt>{k}</dt><dd>{v}</dd></div>{/each}
      </dl>
    </div>
    <div>
      <h3 class="tv-tech__sub">Protocol</h3>
      <dl class="tv-tech__dl">
        {#each protocolRows as [k, v] (k)}<div><dt>{k}</dt><dd>{v}</dd></div>{/each}
      </dl>
    </div>
  </div>

  <h3 class="tv-tech__sub">Contenders</h3>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (keyboard-scrollable region) -->
  <div class="tv-tech__scroll" role="region" aria-label="Contenders table" tabindex="0">
    <table class="tv-tech__table">
      <caption>Contenders, versions and roles</caption>
      <thead><tr><th scope="col">Name</th><th scope="col">Kind</th><th scope="col">Version</th><th scope="col">Role</th><th scope="col">Status</th></tr></thead>
      <tbody>
        {#each report.contenders as c (c.id)}
          <tr class="tv-tech__contender">
            <th scope="row">{c.name}</th><td>{c.kind}</td><td class="tv-tech__mono">{c.version}</td><td>{c.role}</td>
            <td>{c.excluded === null ? "Ranked" : `Excluded: ${c.excluded.reason}`}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>

  <h3 class="tv-tech__sub">Workloads and models</h3>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (keyboard-scrollable region) -->
  <div class="tv-tech__scroll" role="region" aria-label="Workloads table" tabindex="0">
    <table class="tv-tech__table">
      <caption>Workloads, routes and model identifiers</caption>
      <thead><tr><th scope="col">Workload</th><th scope="col">Route</th><th scope="col">Model id</th><th scope="col">Title</th></tr></thead>
      <tbody>
        {#each report.workloads as w (w.id)}
          <tr><th scope="row" class="tv-tech__mono">{w.id}</th><td class="tv-tech__mono">{w.route}</td><td class="tv-tech__mono">{w.model_id}</td><td>{w.title}</td></tr>
        {/each}
      </tbody>
    </table>
  </div>
</section>

<style>
  .tv-tech__block {
    min-width: 0;
  }

  .tv-tech__pair {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-8);
    margin-top: var(--tv-space-8);
  }

  .tv-tech__sub {
    margin: var(--tv-space-8) 0 var(--tv-space-3);
    font-size: var(--tv-size-body);
    font-weight: var(--tv-weight-semibold);
  }

  .tv-tech__pair .tv-tech__sub {
    margin-top: 0;
  }

  .tv-tech__dl {
    display: grid;
    margin: 0;
  }

  .tv-tech__dl > div {
    display: flex;
    justify-content: space-between;
    gap: var(--tv-space-4);
    padding: var(--tv-space-2) 0;
    border-bottom: 1px solid var(--tv-border-panel);
    font-size: var(--tv-size-label);
  }

  .tv-tech__dl dt {
    color: var(--tv-text-muted);
  }

  .tv-tech__dl dd {
    margin: 0;
    font-family: var(--tv-font-mono);
    text-align: right;
    overflow-wrap: anywhere;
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
  }

  .tv-tech__table thead th {
    color: var(--tv-text-muted);
    font-weight: var(--tv-weight-semibold);
    white-space: nowrap;
  }

  .tv-tech__mono {
    font-family: var(--tv-font-mono);
  }

  @media (min-width: 768px) {
    .tv-tech__pair {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
