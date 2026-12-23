<!-- Copyright (c) 2026 Torviello. -->
<!-- The design's section opening: a two-line title with an accent stop. -->
<script lang="ts">
  interface Props {
    lines: readonly string[];
    stop?: string;
  }

  let { lines, stop = "." }: Props = $props();
</script>

<h2 class="tv-section__title tv-head">
  {#each lines as line, i (line)}{#if i > 0}<br />{/if}{line}{/each}<span class="tv-head__stop">{stop}</span>
</h2>

<style>
  .tv-head {
    margin: 0 0 var(--tv-space-8);
    font-size: var(--tv-size-title);
    font-weight: var(--tv-weight-medium);
    letter-spacing: var(--tv-tracking-headline);
    line-height: var(--tv-leading-display);
    color: inherit;
  }

  .tv-head__stop {
    color: var(--tv-action-primary);
  }
</style>
