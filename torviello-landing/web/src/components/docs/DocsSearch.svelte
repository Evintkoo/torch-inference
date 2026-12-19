<!-- Copyright (c) 2026 Torviello. -->
<!-- Search over the whole docs set. The index is a separate chunk, fetched the
     first time the box is used; press "/" anywhere to focus it. -->
<script lang="ts">
  import type { DocsSearchEntry } from "../../content/docs-types";
  import { searchDocs, type SearchHit } from "../../lib/docs-search";
  import { relativeUrl } from "../../lib/site-links";

  let { current, load }: { current: string; load: () => Promise<readonly DocsSearchEntry[]> } = $props();

  let query = $state("");
  let entries = $state<readonly DocsSearchEntry[] | null>(null);
  let failed = $state(false);
  let input: HTMLInputElement | undefined;

  const hits = $derived<SearchHit[]>(entries ? searchDocs(entries, query) : []);

  async function ensureIndex() {
    if (entries || failed) return;
    try {
      entries = await load();
    } catch {
      failed = true;
    }
  }

  function onWindowKey(event: KeyboardEvent) {
    const target = event.target as HTMLElement | null;
    const typing = target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable);
    if (event.key === "/" && !typing) {
      event.preventDefault();
      input?.focus();
    }
  }
</script>

<svelte:window onkeydown={onWindowKey} />

<div class="tv-docs-search" role="search">
  <input
    bind:this={input}
    bind:value={query}
    class="tv-docs-search__input"
    type="search"
    placeholder="Search the docs  ( / )"
    aria-label="Search the docs"
    autocomplete="off"
    onfocus={ensureIndex}
  />
  {#if failed}
    <p class="tv-docs-search__note">Search is unavailable right now.</p>
  {:else if query.trim().length > 1 && entries}
    {#if hits.length === 0}
      <p class="tv-docs-search__note">No page matches “{query.trim()}”.</p>
    {:else}
      <ul class="tv-docs-search__results" aria-label="Search results">
        {#each hits as hit (hit.entry.out)}
          <li>
            <a class="tv-docs-search__hit" href={relativeUrl(current, hit.entry.out)}>
              <span class="tv-docs-search__hit-title">{hit.entry.title}</span>
              <span class="tv-docs-search__hit-snippet">{hit.snippet}</span>
            </a>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</div>

<style>
  .tv-docs-search {
    margin-bottom: var(--tv-space-6);
  }

  .tv-docs-search__input {
    box-sizing: border-box;
    width: 100%;
    padding: var(--tv-space-2) var(--tv-space-3);
    background: var(--tv-surface-glass);
    border: 1px solid var(--tv-border-glass);
    border-radius: var(--tv-radius-control);
    color: var(--tv-text-primary);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-label);
  }

  .tv-docs-search__input::placeholder {
    color: var(--tv-text-muted);
  }

  .tv-docs-search__note {
    margin: var(--tv-space-3) 0 0;
    color: var(--tv-text-muted);
    font-size: var(--tv-size-label);
  }

  .tv-docs-search__results {
    margin: var(--tv-space-3) 0 0;
    padding: 0;
    list-style: none;
    border: 1px solid var(--tv-border-panel);
    border-radius: var(--tv-radius-panel);
    background: var(--tv-surface-card);
  }

  .tv-docs-search__hit {
    display: block;
    padding: var(--tv-space-3);
    border-bottom: 1px solid var(--tv-border-panel);
    text-decoration: none;
  }

  li:last-child > .tv-docs-search__hit {
    border-bottom: 0;
  }

  .tv-docs-search__hit:hover {
    background: var(--tv-surface-glass);
  }

  .tv-docs-search__hit-title {
    display: block;
    color: var(--tv-text-primary);
    font-size: var(--tv-size-label);
    font-weight: var(--tv-weight-semibold);
  }

  .tv-docs-search__hit-snippet {
    display: block;
    margin-top: var(--tv-space-1);
    color: var(--tv-text-muted);
    font-size: var(--tv-size-small);
    line-height: 1.5;
  }
</style>
