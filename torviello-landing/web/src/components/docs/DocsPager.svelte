<!-- Copyright (c) 2026 Torviello. -->
<!-- Previous / next page, in SUMMARY.md order. -->
<script lang="ts">
  import type { DocsPageMeta } from "../../content/docs-types";
  import { relativeUrl } from "../../lib/site-links";

  let { pages, current }: { pages: readonly DocsPageMeta[]; current: string } = $props();

  const index = $derived(pages.findIndex((page) => page.out === current));
  const previous = $derived(index > 0 ? pages[index - 1] : undefined);
  const next = $derived(index >= 0 && index < pages.length - 1 ? pages[index + 1] : undefined);
</script>

<nav class="tv-docs-pager" aria-label="Pagination">
  {#if previous}
    <a class="tv-docs-pager__link" rel="prev" href={relativeUrl(current, previous.out)}>
      <span class="tv-docs-pager__hint">Previous</span>
      <span class="tv-docs-pager__label">{previous.navTitle}</span>
    </a>
  {:else}
    <span></span>
  {/if}
  {#if next}
    <a class="tv-docs-pager__link tv-docs-pager__link--next" rel="next" href={relativeUrl(current, next.out)}>
      <span class="tv-docs-pager__hint">Next</span>
      <span class="tv-docs-pager__label">{next.navTitle}</span>
    </a>
  {/if}
</nav>

<style>
  .tv-docs-pager {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--tv-space-4);
    margin-top: var(--tv-space-12);
    padding-top: var(--tv-space-6);
    border-top: 1px solid var(--tv-border-panel);
  }

  .tv-docs-pager__link {
    display: flex;
    flex-direction: column;
    gap: var(--tv-space-1);
    padding: var(--tv-space-3) var(--tv-space-4);
    border: 1px solid var(--tv-border-panel);
    border-radius: var(--tv-radius-panel);
    text-decoration: none;
  }

  .tv-docs-pager__link:hover {
    border-color: var(--tv-action-primary);
    background: var(--tv-surface-glass);
  }

  .tv-docs-pager__link--next {
    grid-column: 2;
    text-align: right;
  }

  .tv-docs-pager__hint {
    color: var(--tv-text-muted);
    font-size: var(--tv-size-small);
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .tv-docs-pager__label {
    color: var(--tv-text-primary);
    font-weight: var(--tv-weight-semibold);
  }
</style>
