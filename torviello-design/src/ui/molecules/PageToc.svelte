<!-- Copyright (c) 2026 Torviello. -->
<!-- The contents of a long page: beside the text on a wide screen, above it on a
     narrow one. The section being read is marked. -->
<script lang="ts">
  import { onMount } from "svelte";

  let { items, label = "On this page" }: { items: readonly { id: string; label: string }[]; label?: string } = $props();

  let current = $state("");

  onMount(() => {
    // A section is being read while it crosses the upper part of the window.
    const seen = new IntersectionObserver(
      (entries) => {
        for (const e of entries) if (e.isIntersecting) current = e.target.id;
      },
      { rootMargin: "-20% 0px -70% 0px" },
    );
    for (const item of items) {
      const section = document.getElementById(item.id);
      if (section) seen.observe(section);
    }
    return () => seen.disconnect();
  });
</script>

<nav class="tv-toc" aria-label={label}>
  <p class="tv-type-meta">{label}</p>
  {#each items as item (item.id)}
    <a href="#{item.id}" aria-current={current === item.id ? "location" : undefined}>{item.label}</a>
  {/each}
</nav>

<style>
  .tv-toc {
    display: grid;
    align-content: start;
  }

  p {
    margin: 0 0 var(--tv-space-2);
  }

  a {
    display: flex;
    align-items: center;
    min-height: 44px;
    padding-left: var(--tv-space-4);
    border-left: 1px solid var(--tv-border-glass);
    color: var(--tv-text-muted);
    font-size: var(--tv-size-sm);
    text-decoration: none;
  }

  a:hover,
  a[aria-current] {
    color: var(--tv-text-primary);
  }

  a[aria-current] {
    border-left-color: var(--tv-action-primary);
  }

  @media (min-width: 960px) {
    .tv-toc {
      position: sticky;
      top: calc(var(--tv-space-16) + var(--tv-space-12));
      align-self: start;
    }
  }
</style>
