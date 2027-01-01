<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-25: how much of a known limit each one reaches. The dashed track is the
     whole limit; the percentage is text, so colour is never the only sign. -->
<script lang="ts">
  interface Props {
    title: string;
    /** What the full track stands for. */
    limit: string;
    shares: readonly { name: string; percent: number; tone: "engine" | "rival"; text?: string }[];
    /** The row marked elsewhere, by its place. */
    marked?: number | null;
    /** With this, rows can be pointed at and focused, and say which. */
    onmark?: (row: number | null) => void;
  }

  let { title, limit, shares, marked = null, onmark }: Props = $props();
</script>

{#snippet inside(s: Props["shares"][number])}
  <span class="tv-size-sm">{s.name}</span>
  <span class="tv-share__value tv-mono tv-size-sm">{s.text ?? `${s.percent}%`}</span>
  <svg class="tv-share__track" width="100%" height="12" aria-hidden="true" focusable="false">
    <rect class="tv-share__all" x="1" y="1" height="10" rx="3" />
    <rect class="tv-share__fill" x="0" y="0" width="{Math.min(100, Math.max(0.5, s.percent))}%" height="12" rx="3" />
  </svg>
{/snippet}

<figure class="tv-share" data-rows={onmark ? "" : undefined}>
  <figcaption class="tv-size-sm tv-semibold">{title}</figcaption>
  {#each shares as s, i (i)}
    {#if onmark}
      <button type="button" class="tv-share__row" data-tone={s.tone} data-marked={marked === i || undefined}
        onpointerenter={() => onmark(i)} onpointerleave={() => onmark(null)} onfocus={() => onmark(i)} onblur={() => onmark(null)}>
        {@render inside(s)}
      </button>
    {:else}
      <div class="tv-share__row" data-tone={s.tone}>{@render inside(s)}</div>
    {/if}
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

  /* the rows of a tool: the limit beside the title, thin solid tracks */
  .tv-share[data-rows] {
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--tv-space-1) var(--tv-space-3);
    max-width: none;
  }

  [data-rows] figcaption {
    grid-row: 1;
    margin-bottom: var(--tv-space-2);
  }

  [data-rows] p {
    grid-column: 2;
    grid-row: 1;
  }

  button {
    grid-column: 1 / -1;
    width: 100%;
    min-height: 44px;
    padding: var(--tv-space-2) var(--tv-space-2);
    border: 0;
    border-left: 3px solid transparent;
    border-radius: var(--tv-radius-control);
    background: none;
    color: var(--tv-text-primary);
    font-family: var(--tv-font-sans);
    line-height: var(--tv-leading-ui);
    text-align: left;
    overflow-wrap: anywhere;
    cursor: default;
  }

  button:hover,
  [data-marked] {
    background: var(--tv-surface-raised);
  }

  [data-marked] {
    border-left-color: var(--tv-action-primary);
  }

  [data-rows] .tv-share__track {
    height: 4px;
  }

  [data-rows] .tv-share__all {
    stroke: none;
    fill: var(--tv-surface-raised);
    height: 4px;
    width: 100%;
  }

  [data-rows] .tv-share__fill {
    height: 4px;
    fill: var(--tv-text-primary);
  }

  [data-rows] [data-tone="engine"] .tv-share__fill,
  [data-rows] [data-marked] .tv-share__fill {
    fill: var(--tv-action-primary);
  }
</style>
