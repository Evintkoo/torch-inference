<!-- Copyright (c) 2026 Torviello. -->
<!-- The design's headings: lines of a title with an accent stop. "display" is
     the hero, "page" a page's own title, "section" opens a band. -->
<script lang="ts">
  interface Props {
    lines: readonly string[];
    stop?: string;
    variant?: "display" | "page" | "section";
  }

  let { lines, stop = ".", variant = "section" }: Props = $props();
</script>

<svelte:element
  this={variant === "section" ? "h2" : "h1"}
  class="tv-head tv-head--{variant}"
  class:tv-section__title={variant === "section"}
>
  {#each lines as line, i (line)}{#if i > 0}<br />{/if}{line}{/each}<span class="tv-head__stop">{stop}</span>
</svelte:element>

<style>
  .tv-head {
    margin: 0 0 var(--tv-space-6);
    color: inherit;
    font-size: var(--tv-size-title);
    font-weight: var(--tv-weight-medium);
    letter-spacing: var(--tv-tracking-headline);
    line-height: var(--tv-leading-display);
  }

  /* beats .tv-section__title on size and weight */
  .tv-head--section {
    margin-bottom: var(--tv-space-8);
  }

  .tv-head--display {
    font-size: var(--tv-size-headline);
  }

  .tv-head__stop {
    color: var(--tv-action-primary);
  }

  @media (max-width: 780px) {
    .tv-head--display {
      font-size: var(--tv-size-headline-narrow);
    }
  }
</style>
