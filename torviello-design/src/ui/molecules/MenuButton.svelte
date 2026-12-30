<!-- Copyright (c) 2026 Torviello. -->
<!-- A button that opens a menu of choices, one of them in use. Arrows move,
     Escape closes and returns the focus. -->
<script lang="ts">
  interface Item {
    id: string;
    label: string;
    /** A short fact at the end of the row. */
    note?: string;
    /** A second line under the label. */
    about?: string;
    checked?: boolean;
  }

  interface Props {
    /** What is being chosen. */
    name: string;
    /** The choice in use, shown on the button. */
    text: string;
    items: readonly Item[];
    /** A dot before the text: filled when ready, hollow when not. */
    ready?: boolean;
    /** Said to screen readers after the choice, for what the dot shows. */
    state?: string;
    onpick: (id: string) => void;
  }

  let { name, text, items, ready, state: now = "", onpick }: Props = $props();

  let open = $state(false);
  let root: HTMLElement;
  let button: HTMLButtonElement;

  const rows = () => [...root.querySelectorAll<HTMLElement>('[role="menuitemradio"]')];

  /** Runs once the list is in the page. */
  function enter(list: HTMLElement): void {
    (list.querySelector<HTMLElement>('[aria-checked="true"]') ?? rows()[0])?.focus();
  }

  function close(back: boolean): void {
    open = false;
    if (back) button.focus();
  }

  function onkeydown(event: KeyboardEvent): void {
    if (!open) return;
    if (event.key === "Escape") return void (event.preventDefault(), close(true));
    if (event.key === "Tab") return close(false);
    const all = rows();
    const at = all.indexOf(document.activeElement as HTMLElement);
    const to: Record<string, number> = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: all.length - 1 };
    if (!(event.key in to)) return;
    event.preventDefault();
    all[(to[event.key]! + all.length) % all.length]?.focus();
  }

  function onpointerdown(event: Event): void {
    if (open && !root.contains(event.target as Node)) close(false);
  }
</script>

<svelte:window {onpointerdown} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="tv-menu" bind:this={root} {onkeydown}>
  <button bind:this={button} type="button" class="tv-menu__button" aria-haspopup="menu" aria-expanded={open} aria-label="{name}: {text}{now && `, ${now}`}" onclick={() => (open ? close(false) : (open = true))}>
    {#if ready !== undefined}<span class="tv-menu__dot" data-ready={ready} aria-hidden="true"></span>{/if}
    <span class="tv-menu__text">{text}</span>
    <svg viewBox="0 0 12 8" width="10" height="7" aria-hidden="true"><path d="M1 1.5 6 6.5 11 1.5" /></svg>
  </button>
  {#if open}
    <div class="tv-menu__list" role="menu" aria-label={name} use:enter>
      {#each items as item (item.id)}
        <button type="button" role="menuitemradio" tabindex="-1" aria-checked={!!item.checked} onclick={() => (close(true), onpick(item.id))}>
          <span>{item.label}</span>
          <span class="tv-type-muted">{item.note ?? ""}</span>
          {#if item.about}<span class="tv-menu__about tv-type-muted">{item.about}</span>{/if}
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .tv-menu {
    position: relative;
    min-width: 0;
  }

  button {
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-sm);
    color: var(--tv-text-primary);
    background: none;
    border: 0;
    cursor: pointer;
  }

  .tv-menu__button {
    display: flex;
    align-items: center;
    gap: var(--tv-space-2);
    max-width: 100%;
    min-height: 36px;
    padding: 0 var(--tv-space-3);
    border: 1px solid var(--tv-text-muted);
    border-radius: var(--tv-radius-control);
    font-weight: var(--tv-weight-medium);
  }

  .tv-menu__button:hover {
    background: var(--tv-surface-glass);
  }

  .tv-menu__text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tv-menu__dot {
    flex: none;
    width: 8px;
    height: 8px;
    border: 1px solid var(--tv-text-muted);
    border-radius: 50%;
  }

  .tv-menu__dot[data-ready="true"] {
    border-color: var(--tv-accent-secondary);
    background: var(--tv-accent-secondary);
  }

  svg {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
  }

  .tv-menu__list {
    position: absolute;
    top: calc(100% + 4px);
    left: 0;
    z-index: 8;
    width: min(330px, 88vw);
    max-height: 60vh;
    overflow-y: auto;
    padding: var(--tv-space-1);
    border: 1px solid var(--tv-text-muted);
    border-radius: var(--tv-radius-panel);
    background: var(--tv-surface-elevated);
  }

  .tv-menu__list button {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 0 var(--tv-space-3);
    width: 100%;
    min-height: 44px;
    padding: var(--tv-space-2) var(--tv-space-3);
    border-left: 3px solid transparent;
    border-radius: var(--tv-radius-control);
    text-align: left;
    overflow-wrap: anywhere;
  }

  .tv-menu__list button:hover,
  .tv-menu__list button:focus-visible {
    background: var(--tv-surface-raised);
  }

  .tv-menu__list [aria-checked="true"] {
    border-left-color: var(--tv-action-primary);
  }

  .tv-menu__about {
    grid-column: 1 / -1;
  }

  @media (max-width: 820px) {
    .tv-menu__button {
      min-height: 44px;
    }
  }
</style>
