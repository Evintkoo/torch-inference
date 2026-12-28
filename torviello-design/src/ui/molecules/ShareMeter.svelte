<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-25: how much of a known limit each one reaches. The dashed track is the
     whole limit; the percentage is text, so colour is never the only sign. -->
<script lang="ts">
  interface Props {
    title: string;
    /** What the full track stands for. */
    limit: string;
    shares: readonly { name: string; percent: number; tone: "engine" | "rival" }[];
  }

  let { title, limit, shares }: Props = $props();
</script>

<figure class="tv-share">
  <figcaption class="tv-size-sm tv-semibold">{title}</figcaption>
  {#each shares as s (s.name)}
    <div class="tv-share__row" data-tone={s.tone}>
      <span class="tv-size-sm">{s.name}</span>
      <span class="tv-share__value tv-mono tv-size-sm">{s.percent}%</span>
      <svg class="tv-share__track" width="100%" height="12" aria-hidden="true" focusable="false">
        <rect class="tv-share__all" x="1" y="1" height="10" rx="3" />
        <rect class="tv-share__fill" x="0" y="0" width="{Math.min(100, Math.max(0.5, s.percent))}%" height="12" rx="3" />
      </svg>
    </div>
  {/each}
  <p class="tv-type-meta">{limit}</p>
</figure>

<style>
  .tv-share {
    display: grid;
    gap: var(--tv-space-3);
    max-width: var(--tv-measure);
    margin: 0;
  }

  .tv-share__row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--tv-space-1) var(--tv-space-3);
  }

  .tv-share__track {
    display: block;
    grid-column: 1 / -1;
  }

  .tv-share__all {
    width: calc(100% - 2px);
    fill: none;
    stroke: var(--tv-text-muted);
    stroke-dasharray: 5 3;
  }

  .tv-share__fill {
    fill: var(--tv-text-muted);
  }

  [data-tone="engine"] .tv-share__fill {
    fill: var(--tv-action-primary);
  }

  .tv-share p {
    margin: 0;
  }
</style>
