<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-21: what each bar style stands for. Shown once above a set of charts. -->
<script lang="ts">
  import { CEILING_TAG } from "../../content/benchmark-derive";

  let {
    hasAuth = false,
    hasWhisker = true,
    hasCeiling = true,
  }: { hasAuth?: boolean; hasWhisker?: boolean; hasCeiling?: boolean } = $props();
</script>

<div class="tv-legend" role="group" aria-label="How to read the bars">
  <span class="tv-legend__item"><i class="tv-legend__sw" data-tone="engine"></i>Torviello engine</span>
  {#if hasAuth}<span class="tv-legend__item"><i class="tv-legend__sw" data-tone="auth"></i>Engine with login on</span>{/if}
  <span class="tv-legend__item"><i class="tv-legend__sw" data-tone="rival"></i>Rival server</span>
  {#if hasCeiling}<span class="tv-legend__item"><i class="tv-legend__sw" data-tone="ceiling"></i>{CEILING_TAG} (the model alone, not a rival)</span>{/if}
  {#if hasWhisker}<span class="tv-legend__item"><i class="tv-legend__sw" data-tone="whisker"></i>whisker: slowest to fastest run</span>{/if}
</div>

<style>
  .tv-legend {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tv-space-2) var(--tv-space-6);
    margin-top: var(--tv-space-4);
    color: var(--tv-text-muted);
    font-size: var(--tv-size-label);
  }

  .tv-legend__item {
    display: inline-flex;
    align-items: center;
    gap: var(--tv-space-2);
  }

  .tv-legend__sw {
    display: inline-block;
    width: 20px;
    height: 10px;
    border-radius: 3px;
    background: rgba(169, 185, 209, 0.46);
  }

  .tv-legend__sw[data-tone="engine"] {
    background: var(--tv-action-primary);
  }

  .tv-legend__sw[data-tone="auth"] {
    background: var(--tv-accent-orange-light);
    opacity: 0.5;
  }

  .tv-legend__sw[data-tone="ceiling"] {
    background: none;
    border: 1.5px dashed var(--tv-text-muted);
  }

  .tv-legend__sw[data-tone="whisker"] {
    height: 0;
    border-top: 1.5px solid var(--tv-text-primary);
    border-radius: 0;
    background: none;
  }
</style>
