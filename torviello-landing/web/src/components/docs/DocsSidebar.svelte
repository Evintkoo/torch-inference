<!-- Copyright (c) 2026 Torviello. -->
<!-- The docs table of contents, grouped by the sections SUMMARY.md declares.
     The current page is marked with aria-current. -->
<script lang="ts">
  import type { DocsPageMeta } from "../../content/docs-types";
  import { relativeUrl } from "../../lib/site-links";

  let { pages, current }: { pages: readonly DocsPageMeta[]; current: string } = $props();

  const sections = $derived.by(() => {
    const groups: Array<{ title: string | null; pages: DocsPageMeta[] }> = [];
    for (const page of pages) {
      const last = groups.at(-1);
      if (last && last.title === page.section) last.pages.push(page);
      else groups.push({ title: page.section, pages: [page] });
    }
    return groups;
  });
</script>

<nav class="tv-docs-nav" aria-label="Documentation">
  {#each sections as section (section.title ?? "")}
    {#if section.title}<p class="tv-docs-nav__title">{section.title}</p>{/if}
    <ul class="tv-docs-nav__list">
      {#each section.pages as page (page.out)}
        <li>
          <a
            class="tv-docs-nav__link"
            href={relativeUrl(current, page.out)}
            aria-current={page.out === current ? "page" : undefined}>{page.navTitle}</a
          >
        </li>
      {/each}
    </ul>
  {/each}
</nav>

<style>
  .tv-docs-nav__title {
    margin: var(--tv-space-6) 0 var(--tv-space-2);
    color: var(--tv-text-muted);
    font-size: var(--tv-size-small);
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .tv-docs-nav__title:first-child {
    margin-top: 0;
  }

  .tv-docs-nav__list {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .tv-docs-nav__link {
    display: block;
    padding: var(--tv-space-1) var(--tv-space-3);
    border-left: 2px solid var(--tv-border-panel);
    color: var(--tv-text-muted);
    font-size: var(--tv-size-label);
    line-height: 1.5;
    text-decoration: none;
  }

  .tv-docs-nav__link:hover {
    color: var(--tv-text-primary);
    border-left-color: var(--tv-border-panel-strong);
  }

  .tv-docs-nav__link[aria-current="page"] {
    color: var(--tv-text-primary);
    border-left-color: var(--tv-action-primary);
    background: var(--tv-surface-glass);
  }
</style>
