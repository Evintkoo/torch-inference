<!-- Copyright (c) 2026 Torviello. -->
<!-- What uses the computer's memory, and what one more model would add. Where
     the parts would be too small to read, the bar is a stated share of the
     memory. An unknown number is said, never drawn as nothing. -->
<script lang="ts">
  interface Part {
    id: string;
    name: string;
    bytes: number | null;
    kind: "engine" | "loaded" | "add";
    /** The room it takes in the bar, where that is not its own figure. */
    drawn?: number;
    /** Said after the figure, such as when it was measured. */
    note?: string;
    /** Said where there is no figure; "not known" without it. */
    missing?: string;
  }

  interface Props {
    /** The computer's memory; null when it is not known. */
    total: number | null;
    parts: readonly Part[];
    /** What is used now, as measured; left out, it is the sum of the parts. */
    used?: number | null;
    format: (bytes: number) => string;
  }

  let { total, parts, used, format }: Props = $props();

  const known = $derived(parts.filter((p): p is Part & { bytes: number } => p.bytes !== null));
  const room = (p: Part & { bytes: number }) => p.drawn ?? p.bytes;
  const sum = $derived(known.reduce((all, p) => all + room(p), 0));
  const divisor = $derived.by(() => {
    let by = 1;
    if (total !== null && sum > 0 && sum < total / 4) while (by < 64 && total / (by * 2) >= sum) by *= 2;
    return by;
  });
  const summed = $derived.by(() => {
    const now = parts.filter((p) => p.kind !== "add");
    return now.every((p) => p.bytes !== null) ? now.reduce((all, p) => all + p.bytes!, 0) : null;
  });
  const words = (p: Part) =>
    `${p.name} ${p.kind === "add" ? "would add " : ""}${p.bytes === null ? (p.missing ?? "not known") : `${format(p.bytes)}${p.note ? ` ${p.note}` : ""}`}`;
  const summary = $derived.by(() => {
    const now = used === undefined ? summed : used;
    const unused = used === null ? "What Torviello uses is not known. " : "";
    if (total === null) {
      const known = used !== undefined && used !== null ? `${format(used)} used by Torviello. ` : unused;
      return `${known}This computer's memory: not known`;
    }
    return now === null ? `${unused}This computer has ${format(total)}${unused ? "." : ""}` : `${format(now)} of ${format(total)} used by Torviello`;
  });
</script>

<div class="tv-memory">
  <div class="tv-memory__top">
    <h2 class="tv-semibold">Memory on this computer</h2>
    <span class="tv-type-muted">{summary}</span>
  </div>
  <div class="tv-memory__bar" role="img" aria-label="{summary.replace(/\.$/, '')}. {parts.map(words).join(', ')}">
    {#if total !== null}
      {#each known as p (p.id)}
        <div data-part={p.name} data-kind={p.kind} style:flex-basis="{(room(p) / (total / divisor)) * 100}%" title={words(p)}></div>
      {/each}
    {/if}
  </div>
  <div class="tv-memory__legend">
    {#each parts as p (p.id)}
      <span data-kind={p.kind}>
        <i aria-hidden="true"></i> <b class="tv-semibold">{p.name}</b>
        <span class="tv-type-muted">{words(p).slice(p.name.length + 1)}</span>
      </span>
    {/each}
  </div>
  {#if divisor > 1 && total !== null}
    <p class="tv-type-muted">The bar shows {format(total / divisor)} of your {format(total)}.</p>
  {/if}
</div>

<style>
  .tv-memory {
    display: grid;
    gap: var(--tv-space-2);
  }

  .tv-memory__top {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: var(--tv-space-1) var(--tv-space-3);
  }

  h2,
  p {
    margin: 0;
    max-width: none;
    font-size: var(--tv-size-sm);
  }

  .tv-memory__bar {
    display: flex;
    height: 32px;
    overflow: hidden;
    border: 1px solid var(--tv-text-muted);
    border-radius: var(--tv-radius-control);
  }

  .tv-memory__bar div {
    box-sizing: border-box;
    flex: 0 1 auto;
    min-width: 3px;
    border-right: 1px solid var(--tv-surface-base);
  }

  [data-kind="engine"] i,
  .tv-memory__bar [data-kind="engine"] {
    background: color-mix(in srgb, var(--tv-text-primary) 45%, transparent);
  }

  [data-kind="loaded"] i,
  .tv-memory__bar [data-kind="loaded"] {
    background: var(--tv-action-primary);
  }

  [data-kind="add"] i,
  .tv-memory__bar [data-kind="add"] {
    background: repeating-linear-gradient(135deg, var(--tv-action-primary) 0 3px, transparent 3px 7px);
  }

  .tv-memory__legend {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tv-space-1) var(--tv-space-6);
    overflow-wrap: anywhere;
  }

  i {
    display: inline-block;
    width: 10px;
    height: 10px;
  }
</style>
