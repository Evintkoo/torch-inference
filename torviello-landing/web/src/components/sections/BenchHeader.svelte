<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-17: head of the report page. The LOCAL-ONLY label, the run date and the
     host are always visible and never implied away. -->
<script lang="ts">
  import { page } from "../../content/benchmark-copy";
  import type { BenchmarkReport } from "../../content/benchmark-report";
  import SectionLabel from "../ui/SectionLabel.svelte";

  /** Compact head for the story view: title and facts only. */
  let { report, compact = false }: { report: BenchmarkReport; compact?: boolean } = $props();
</script>

<header class="tv-benchhead" data-compact={compact}>
  <SectionLabel label={page.eyebrow} accent />
  <h1 class="tv-benchhead__title">{page.title}</h1>
  {#if !compact}<p class="tv-benchhead__intro">{page.intro}</p>{/if}
  <ul class="tv-benchhead__facts">
    <li class="tv-benchhead__label" data-label="local-only">{report.label}</li>
    <li><span class="tv-benchhead__k">Run date</span> <time datetime={report.date}>{report.date}</time></li>
    <li>
      <span class="tv-benchhead__k">Host</span>
      {report.host.chip}, {report.host.cores} cores, {report.host.ram_gb} GB, {report.host.os}
    </li>
  </ul>
  {#if !compact}<p class="tv-benchhead__scope">{page.scope}</p>{/if}
</header>

<style>
  .tv-benchhead {
    padding-top: var(--tv-space-12);
  }

  .tv-benchhead__title {
    margin: 0;
    max-width: 18ch;
    font-size: clamp(40px, 7vw, var(--tv-size-display));
    font-weight: var(--tv-weight-semibold);
    letter-spacing: -0.04em;
    line-height: 1;
  }

  .tv-benchhead[data-compact="true"] {
    padding-top: var(--tv-space-8);
  }

  .tv-benchhead[data-compact="true"] .tv-benchhead__title {
    font-size: clamp(28px, 5vw, 40px);
    max-width: none;
  }

  .tv-benchhead[data-compact="true"] .tv-benchhead__facts {
    margin-top: var(--tv-space-4);
  }

  .tv-benchhead__intro {
    margin: var(--tv-space-6) 0 0;
    max-width: 62ch;
    color: var(--tv-text-muted);
    font-size: calc(var(--tv-size-body) * 1.125);
    line-height: 1.65;
  }

  .tv-benchhead__facts {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--tv-space-3) var(--tv-space-6);
    margin: var(--tv-space-8) 0 0;
    padding: 0;
    list-style: none;
    font-size: var(--tv-size-label);
  }

  .tv-benchhead__label {
    padding: var(--tv-space-2) var(--tv-space-4);
    border: 2px solid var(--tv-action-primary);
    border-radius: var(--tv-radius-control);
    color: var(--tv-action-primary);
    font-family: var(--tv-font-mono);
    font-weight: var(--tv-weight-semibold);
    letter-spacing: 0.08em;
  }

  .tv-benchhead__k {
    margin-right: var(--tv-space-2);
    color: var(--tv-text-muted);
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .tv-benchhead__scope {
    margin: var(--tv-space-4) 0 0;
    max-width: 62ch;
    color: var(--tv-text-muted);
    font-size: var(--tv-size-label);
  }
</style>
