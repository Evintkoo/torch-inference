<!-- Copyright (c) 2026 Torviello. -->
<!-- "On this page": the h2/h3 headings of the current document, with the one
     being read marked. Renders nothing for a page without sub-headings. -->
<script lang="ts">
  import { onMount } from "svelte";

  import type { DocsHeading } from "../../content/docs-types";

  let { headings }: { headings: readonly DocsHeading[] } = $props();
  let active = $state("");

  onMount(() => {
    const targets = headings.map((h) => document.getElementById(h.id)).filter((el): el is HTMLElement => el !== null);
    if (targets.length === 0 || typeof IntersectionObserver === "undefined") return;
    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) if (entry.isIntersecting) active = entry.target.id;
      },
      { rootMargin: "-96px 0px -70% 0px" },
    );
    for (const target of targets) observer.observe(target);
    return () => observer.disconnect();
  });
</script>

{#if headings.length > 0}
  <nav class="tv-docs-toc" aria-label="On this page">
    <p class="tv-docs-toc__title">On this page</p>
    <ul class="tv-docs-toc__list">
      {#each headings as heading (heading.id)}
        <li class:tv-docs-toc__item--sub={heading.depth === 3}>
          <a class="tv-docs-toc__link" href={`#${heading.id}`} aria-current={heading.id === active ? "location" : undefined}
            >{heading.text}</a
          >
        </li>
      {/each}
    </ul>
  </nav>
{/if}

<style>
  .tv-docs-toc__title {
    margin: 0 0 var(--tv-space-3);
    color: var(--tv-text-muted);
    font-size: var(--tv-size-small);
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .tv-docs-toc__list {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .tv-docs-toc__item--sub {
    padding-left: var(--tv-space-3);
  }

  .tv-docs-toc__link {
    display: block;
    padding: var(--tv-space-1) 0;
    color: var(--tv-text-muted);
    font-size: var(--tv-size-label);
    line-height: 1.45;
    text-decoration: none;
  }

  .tv-docs-toc__link:hover,
  .tv-docs-toc__link[aria-current="location"] {
    color: var(--tv-text-primary);
  }

  .tv-docs-toc__link[aria-current="location"] {
    color: var(--tv-accent-orange-light);
  }
</style>
