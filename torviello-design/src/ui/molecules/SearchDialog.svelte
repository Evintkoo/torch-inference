<!-- Copyright (c) 2026 Torviello. -->
<!-- A search over what can be opened or done: a combobox in a native dialog.
     The focus stays in the field; arrows move, Enter runs, Escape closes and
     the focus goes back. -->
<script lang="ts">
  interface Item {
    id: string;
    label: string;
    /** The heading it is listed under. */
    group: string;
    /** Other names it is found by. */
    keywords?: string;
    run: () => void;
  }

  interface Props {
    open?: boolean;
    items: readonly Item[];
  }

  let { open = $bindable(false), items }: Props = $props();

  const uid = $props.id();
  let dialog: HTMLDialogElement;
  let field = $state<HTMLInputElement>();
  let query = $state("");
  let at = $state(0);
  let back: HTMLElement | null = null;

  const found = $derived.by(() => {
    const terms = query.toLowerCase().split(/\s+/).filter(Boolean);
    const hits = items.filter((i) => terms.every((t) => `${i.label} ${i.group} ${i.keywords ?? ""}`.toLowerCase().includes(t)));
    const groups = [...new Set(items.map((i) => i.group))];
    return groups.flatMap((group) => hits.filter((i) => i.group === group));
  });
  const groups = $derived([...new Set(found.map((i) => i.group))]);
  const active = $derived(found.length ? `${uid}-${Math.min(at, found.length - 1)}` : undefined);

  $effect(() => {
    if (open && !dialog.open) {
      back = document.activeElement as HTMLElement | null;
      query = "";
      at = 0;
      dialog.showModal();
      field?.focus();
    } else if (!open && dialog.open) dialog.close();
  });

  $effect(() => {
    if (open && active) document.getElementById(active)?.scrollIntoView?.({ block: "nearest" });
  });

  function close(): void {
    open = false;
    if (dialog.open) dialog.close();
    back?.focus();
    back = null;
  }

  function run(item: Item): void {
    close();
    item.run();
  }

  function onkeydown(event: KeyboardEvent): void {
    const step = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
    if (step && found.length) at = (Math.min(at, found.length - 1) + step + found.length) % found.length;
    else if (event.key === "Enter" && found.length) run(found[Math.min(at, found.length - 1)]!);
    else if (event.key === "Escape") close();
    else return;
    event.preventDefault();
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog bind:this={dialog} class="tv-search" aria-label="Search" onclose={() => open && !dialog.open && close()} onclick={(e) => e.target === dialog && close()}>
  {#if open}
    <input bind:this={field} bind:value={query} type="text" role="combobox" aria-expanded="true" aria-controls="{uid}-list"
      aria-activedescendant={active} aria-label="Search" placeholder="Go to a screen, model or action" autocomplete="off" spellcheck="false"
      oninput={() => (at = 0)} {onkeydown} />
    <div id="{uid}-list" role="listbox" aria-label="Results" class="tv-search__list">
      {#each groups as group, g (group)}
        <div role="group" aria-labelledby="{uid}-g{g}">
          <div id="{uid}-g{g}" class="tv-search__group tv-type-muted">{group}</div>
          {#each found as item, i (item.id)}
            {#if item.group === group}
              <!-- svelte-ignore a11y_interactive_supports_focus -->
              <div id="{uid}-{i}" role="option" aria-selected={active === `${uid}-${i}`} onclick={() => run(item)} onpointermove={() => (at = i)}>{item.label}</div>
            {/if}
          {/each}
        </div>
      {/each}
    </div>
    <p class="tv-search__none tv-type-muted" role="status">{found.length ? "" : "Nothing matches. Try the name of a screen or a model."}</p>
  {/if}
</dialog>

<style>
  .tv-search {
    width: min(560px, 92vw);
    margin-top: 12vh;
    padding: 0;
    overflow: hidden;
    color: var(--tv-text-primary);
    background: var(--tv-surface-elevated);
    border: 1px solid var(--tv-text-muted);
    border-radius: var(--tv-radius-panel);
  }

  .tv-search::backdrop {
    background: color-mix(in srgb, var(--tv-surface-base) 70%, transparent);
  }

  input {
    box-sizing: border-box;
    width: 100%;
    min-height: 56px;
    padding: 0 var(--tv-space-4);
    border: 0;
    border-bottom: 1px solid var(--tv-text-muted);
    background: none;
    color: inherit;
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-base);
  }

  input:focus-visible {
    outline-offset: -2px;
  }

  .tv-search__list {
    max-height: 50vh;
    overflow-y: auto;
    padding: var(--tv-space-1);
  }

  .tv-search__group {
    padding: var(--tv-space-2) var(--tv-space-3) var(--tv-space-1);
    font-size: var(--tv-size-xs);
  }

  [role="option"] {
    display: flex;
    align-items: center;
    min-height: 44px;
    padding: 0 var(--tv-space-3);
    border-left: 3px solid transparent;
    border-radius: var(--tv-radius-control);
    cursor: pointer;
    overflow-wrap: anywhere;
  }

  [role="option"][aria-selected="true"] {
    background: var(--tv-surface-raised);
    border-left-color: var(--tv-action-primary);
  }

  p {
    margin: 0;
    padding: var(--tv-space-3) var(--tv-space-4);
  }

  p:empty {
    padding: 0;
  }
</style>
