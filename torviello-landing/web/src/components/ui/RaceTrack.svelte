<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-17 story: the race picture. One lane per runner, all from the same start
     line; the engine lane is the accent, rivals one neutral, a runner that sat
     out is dashed and says why in text. The svg is decoration: the names and
     reasons are real text. -->
<script lang="ts">
  interface Runner {
    id: string;
    name: string;
    engine: boolean;
    sitsOut: string | null;
    reference?: boolean;
  }

  let { runners, uid }: { runners: readonly Runner[]; uid: string } = $props();
</script>

<figure class="tv-race" aria-labelledby="{uid}-cap">
  <figcaption class="tv-race__cap" id="{uid}-cap">
    All runners start from the same line, on the same machine.
  </figcaption>
  <ul class="tv-race__lanes">
    {#each runners as runner (runner.id)}
      <li
        class="tv-race__lane"
        data-engine={runner.engine}
        data-sits-out={runner.sitsOut !== null}
      >
        <span class="tv-race__name">{runner.name}</span>
        {#if runner.sitsOut !== null}<span class="tv-race__note">Sat out: {runner.sitsOut}</span>{/if}
        {#if runner.reference}<span class="tv-race__note">Reference: the model alone, no web layer</span>{/if}
        <svg class="tv-race__svg" width="100%" height="20" aria-hidden="true" focusable="false">
          <title>{runner.name}{runner.sitsOut !== null ? ", sat out" : ""}</title>
          <line class="tv-race__line" x1="8" x2="calc(100% - 8px)" y1="10" y2="10" stroke-dasharray={runner.sitsOut !== null ? "4 6" : undefined} />
          <circle class="tv-race__start" cx="8" cy="10" r="6" />
          <line class="tv-race__finish" x1="calc(100% - 4px)" x2="calc(100% - 4px)" y1="1" y2="19" />
        </svg>
      </li>
    {/each}
  </ul>
</figure>

<style>
  .tv-race {
    margin: 0;
  }

  .tv-race__cap {
    margin-bottom: var(--tv-space-4);
    color: var(--tv-text-muted);
    font-size: var(--tv-size-label);
  }

  .tv-race__lanes {
    display: grid;
    gap: var(--tv-space-3);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .tv-race__lane {
    display: grid;
    gap: var(--tv-space-1);
    padding-bottom: var(--tv-space-3);
    border-bottom: 1px solid var(--tv-border-panel);
  }

  .tv-race__name {
    font-size: calc(var(--tv-size-body) * 1.125);
    font-weight: var(--tv-weight-semibold);
  }

  .tv-race__lane[data-engine="true"] .tv-race__name {
    color: var(--tv-action-primary);
  }

  .tv-race__note {
    color: var(--tv-text-muted);
    font-size: var(--tv-size-label);
  }

  .tv-race__svg {
    display: block;
    overflow: visible;
  }

  .tv-race__line {
    stroke: color-mix(in srgb, var(--tv-text-primary) 45%, var(--tv-surface-base));
    stroke-width: 4;
    stroke-linecap: round;
  }

  .tv-race__lane[data-engine="true"] .tv-race__line,
  .tv-race__lane[data-engine="true"] .tv-race__start {
    stroke: var(--tv-action-primary);
    fill: var(--tv-action-primary);
  }

  .tv-race__lane[data-sits-out="true"] .tv-race__line {
    stroke: var(--tv-text-muted);
    stroke-width: 2;
  }

  .tv-race__start {
    fill: color-mix(in srgb, var(--tv-text-primary) 45%, var(--tv-surface-base));
  }

  .tv-race__lane[data-sits-out="true"] .tv-race__start {
    fill: none;
    stroke: var(--tv-text-muted);
    stroke-width: 2;
  }

  .tv-race__finish {
    stroke: var(--tv-text-primary);
    stroke-width: 2;
  }
</style>
