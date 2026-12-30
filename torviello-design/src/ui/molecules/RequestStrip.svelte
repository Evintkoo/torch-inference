<!-- Copyright (c) 2026 Torviello. -->
<!-- One bar per request, its height the time it took. The bars are thinner than
     a target may be, so the strip is one target and one Tab stop: left and
     right move, Enter opens, a click opens the nearest request that can be
     opened. On a phone a tap opens the list of them instead. -->
<script lang="ts">
  interface Request {
    id: string;
    /** The model that answered. */
    name: string;
    ms: number | null;
    error: string | null;
    /** Sent by this page. */
    own: boolean;
    /** Its photo and answer can be brought back. */
    openable: boolean;
  }

  interface Props {
    requests: readonly Request[];
    /** Every request that can be opened, oldest first; the bars hold only the newest that fit. */
    kept?: readonly { id: string; name: string; ms: number | null }[];
    /** The request on view. */
    current?: string;
    onopen: (id: string) => void;
  }

  let { requests, kept, current = "", onopen }: Props = $props();

  const uid = $props.id();
  // a 9px bar and the space beside it
  const SLOT = 13;
  let width = $state(0);
  let frozen = $state.raw<readonly Request[] | null>(null);
  let picked = $state("");
  let hovered = $state("");
  let focused = $state(false);
  let dismissed = $state(false);
  let said = $state("");
  let list: HTMLElement;
  let dialog: HTMLDialogElement;
  let listing = $state(false);
  let tipAt = $state(0);

  const all = $derived(frozen ?? requests);
  const shown = $derived(width ? all.slice(-Math.max(1, Math.floor(width / SLOT))) : all);
  const at = $derived.by(() => {
    const found = shown.findIndex((r) => r.id === picked);
    return found < 0 ? shown.length - 1 : found;
  });
  const openable = $derived(shown.filter((r) => r.openable));
  const listed = $derived(kept ?? all.filter((r) => r.openable));
  const about = $derived(dismissed ? undefined : shown.find((r) => r.id === hovered) ?? (focused ? shown[at] : undefined));

  const time = (r: { ms: number | null }) => (r.ms === null ? "time not known" : r.ms < 1 ? "under 1 ms" : `${Math.round(r.ms).toLocaleString("en-US")} ms`);
  const label = (r: Request) => `${r.name}, ${r.error === null ? time(r) : `failed: ${r.error}`}${r.own ? ", from this page" : ""}`;
  // log scale up to a second, so a fast model and a slow one both read
  const height = (ms: number | null) => (ms === null ? 8 : Math.max(8, Math.min(100, (Math.log10(ms + 1) / 3) * 100)));
  const bar = (i: number) => list.querySelectorAll<HTMLElement>('[role="option"]')[i];

  $effect(() => {
    if (!about) return;
    const element = bar(shown.indexOf(about));
    if (element) tipAt = element.offsetLeft + list.offsetLeft + element.offsetWidth / 2;
  });

  function open(id: string): void {
    said = "";
    onopen(id);
  }

  function showList(): void {
    listing = true;
    dialog.showModal();
  }

  function hideList(): void {
    listing = false;
    dialog.close();
  }

  const narrow = () => window.matchMedia?.("(max-width: 820px)").matches;

  function onclick(event: MouseEvent): void {
    if (narrow()) return showList();
    let best: { id: string; far: number } | undefined;
    shown.forEach((r, i) => {
      if (!r.openable) return;
      const box = bar(i)!.getBoundingClientRect();
      const far = Math.abs(event.clientX - (box.left + box.width / 2));
      if (!best || far < best.far) best = { id: r.id, far };
    });
    if (!best) return;
    picked = best.id;
    open(best.id);
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key === "Escape") return void (dismissed = true);
    const to: Record<string, number> = { ArrowLeft: at - 1, ArrowRight: at + 1, Home: 0, End: shown.length - 1 };
    if (event.key === "Enter") {
      const request = shown[at];
      if (narrow()) showList();
      else if (request?.openable) open(request.id);
      else if (request) said = "This request cannot be opened: it came from another program, or its photo is no longer kept.";
    } else if (event.key in to) {
      picked = shown[Math.max(0, Math.min(shown.length - 1, to[event.key]!))]?.id ?? "";
      dismissed = false;
      said = "";
    } else return;
    event.preventDefault();
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="tv-strip" onpointerleave={() => (hovered = "")}>
  <p class="tv-strip__head">
    <span class="tv-semibold">Requests</span>
    <span class="tv-type-muted">{frozen ? "paused" : shown.length ? `last ${shown.length}` : "none yet"}</span>
  </p>
  <div class="tv-strip__middle">
    <div bind:this={list} bind:clientWidth={width} class="tv-strip__bars" role="listbox" tabindex="0" aria-orientation="horizontal"
      aria-label="Requests, oldest first" aria-activedescendant={shown.length ? `${uid}-${at}` : undefined}
      data-openable={openable.length > 0} {onclick} {onkeydown}
      onfocus={() => ((focused = true), (dismissed = false))} onblur={() => (focused = false)}>
      {#each shown as r, i (r.id)}
        <!-- svelte-ignore a11y_interactive_supports_focus -->
        <span id="{uid}-{i}" role="option" aria-selected={i === at} aria-label={label(r)}
          data-own={r.own || undefined} data-failed={r.error !== null || undefined} data-current={r.id === current || undefined}
          onpointerenter={() => ((hovered = r.id), (dismissed = false))}>
          <span class="tv-strip__bar" style:height="{height(r.ms)}%"></span>
          <span class="tv-strip__mark"></span>
        </span>
      {/each}
    </div>
    {#if !shown.length}<p class="tv-strip__empty tv-type-muted">No requests yet. Add a photo and it shows here.</p>{/if}
  </div>
  <p class="tv-strip__legend tv-type-muted">Taller is slower. Hollow failed.<br />Orange with a dot is from this page.</p>
  <button type="button" class="tv-strip__pause" onclick={() => (frozen = frozen ? null : [...requests])}>{frozen ? "Continue" : "Pause"}</button>
  <p class="tv-strip__said" role="status">{said}</p>
  {#if about}
    <div class="tv-strip__tip" data-tip style:left="clamp(100px, {tipAt}px, calc(100% - 100px))">
      <span>{about.name}</span>
      <span class="tv-mono">{about.error === null ? time(about) : `Failed: ${about.error}`}</span>
      {#if about.openable}<span class="tv-type-muted">Click or press Enter to bring it back</span>{/if}
    </div>
  {/if}
</div>

<dialog bind:this={dialog} class="tv-strip__list" aria-label="Requests from this page" onclose={() => (listing = dialog.open)}>
  {#if listing}
    <h2 class="tv-semibold">Requests from this page</h2>
    {#each listed.toReversed() as r (r.id)}
      <button type="button" onclick={() => (hideList(), open(r.id))}><span>{r.name}</span><span class="tv-mono">{time(r)}</span></button>
    {:else}
      <p class="tv-type-muted">None yet. Add a photo and it is listed here.</p>
    {/each}
    <button type="button" onclick={hideList}>Close</button>
  {/if}
</dialog>

<style>
  .tv-strip {
    position: relative;
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto auto;
    gap: var(--tv-space-4);
    align-items: center;
    padding: var(--tv-space-3) var(--tv-space-4);
  }

  p,
  h2 {
    margin: 0;
    max-width: none;
    font-size: var(--tv-size-sm);
  }

  .tv-strip__head {
    display: grid;
    min-width: 64px;
  }

  .tv-strip__middle {
    position: relative;
    min-width: 0;
  }

  .tv-strip__bars {
    display: flex;
    justify-content: flex-end;
    align-items: stretch;
    gap: var(--tv-space-1);
    height: 56px;
    overflow: hidden;
  }

  .tv-strip__bars[data-openable="true"] {
    cursor: pointer;
  }

  .tv-strip__bars:focus-visible {
    outline-offset: 2px;
  }

  [role="option"] {
    display: flex;
    flex: 0 0 9px;
    flex-direction: column;
    justify-content: flex-end;
    gap: var(--tv-space-1);
  }

  /* the bars share what is left above the mark */
  .tv-strip__bar {
    box-sizing: border-box;
    flex: 0 1 auto;
    min-height: 4px;
    border-radius: calc(var(--tv-radius-control) / 4);
    background: color-mix(in srgb, var(--tv-text-primary) 45%, transparent);
  }

  .tv-strip__mark {
    flex: none;
    width: 5px;
    height: 5px;
    margin: 0 auto;
    border-radius: 50%;
  }

  [data-own] .tv-strip__bar,
  [data-own] .tv-strip__mark {
    background: color-mix(in srgb, var(--tv-action-primary) 75%, transparent);
  }

  [data-current] .tv-strip__bar {
    background: var(--tv-action-primary);
  }

  [data-current] .tv-strip__mark {
    width: 9px;
    border-radius: 1px;
    background: var(--tv-text-primary);
  }

  [data-failed] .tv-strip__bar {
    border: 2px solid var(--tv-action-primary-hover);
    background: none;
    min-height: 10px;
  }

  [role="option"]:hover .tv-strip__bar,
  .tv-strip__bars:focus-visible [aria-selected="true"] .tv-strip__bar {
    outline: 1px solid var(--tv-text-primary);
    outline-offset: 0;
  }

  .tv-strip__empty {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    pointer-events: none;
  }

  .tv-strip__legend {
    text-align: right;
  }

  button {
    min-height: 36px;
    padding: 0 var(--tv-space-3);
    border: 1px solid var(--tv-text-muted);
    border-radius: var(--tv-radius-control);
    background: none;
    color: var(--tv-text-primary);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-sm);
    cursor: pointer;
  }

  button:hover {
    background: var(--tv-surface-raised);
  }

  .tv-strip__said {
    position: absolute;
    right: var(--tv-space-4);
    bottom: 100%;
    background: var(--tv-surface-elevated);
    padding: var(--tv-space-1) var(--tv-space-3);
    border-radius: var(--tv-radius-control);
  }

  .tv-strip__said:empty {
    padding: 0;
  }

  .tv-strip__tip {
    position: absolute;
    bottom: 100%;
    z-index: 9;
    display: grid;
    box-sizing: border-box;
    width: 200px;
    padding: var(--tv-space-2) var(--tv-space-3);
    transform: translateX(-50%);
    border: 1px solid var(--tv-text-muted);
    border-radius: var(--tv-radius-control);
    background: var(--tv-surface-elevated);
    overflow-wrap: anywhere;
  }

  .tv-strip__list {
    box-sizing: border-box;
    width: min(440px, 92vw);
    max-height: 70vh;
    padding: var(--tv-space-4);
    border: 1px solid var(--tv-text-muted);
    border-radius: var(--tv-radius-panel);
    background: var(--tv-surface-elevated);
    color: var(--tv-text-primary);
  }

  .tv-strip__list::backdrop {
    background: color-mix(in srgb, var(--tv-surface-base) 70%, transparent);
  }

  .tv-strip__list button {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--tv-space-3);
    width: 100%;
    min-height: 44px;
    margin-top: var(--tv-space-2);
    text-align: left;
  }

  @media (max-width: 820px) {
    .tv-strip {
      grid-template-columns: auto minmax(0, 1fr) auto;
      gap: var(--tv-space-2);
      padding: var(--tv-space-2) var(--tv-space-3);
    }

    .tv-strip__bars {
      height: 44px;
    }

    .tv-strip__legend {
      display: none;
    }

    button {
      min-height: 44px;
    }
  }
</style>
