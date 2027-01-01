<!-- Copyright (c) 2026 Torviello. -->
<!-- One screen of the local app: a top bar, the work, and the details of what is
     selected. On a phone the details follow the work and the screen scrolls. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    /** Names the screen for screen readers. */
    label: string;
    /** Names the work area, which may take the focus. */
    workLabel?: string;
    bar: Snippet;
    children: Snippet;
    details?: Snippet;
  }

  let { label, workLabel = label, bar, children, details }: Props = $props();
</script>

<section class="tv-screen" aria-label={label} data-details={!!details}>
  <div class="tv-screen__bar" tabindex="-1" data-region>{@render bar()}</div>
  <div class="tv-screen__work" role="group" aria-label={workLabel} tabindex="-1" data-region>{@render children()}</div>
  {#if details}<div class="tv-screen__details" tabindex="-1" data-region>{@render details()}</div>{/if}
</section>

<style>
  .tv-screen {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto minmax(0, 1fr);
    height: 100%;
    min-height: 0;
  }

  .tv-screen[data-details="true"] {
    grid-template-columns: minmax(0, 1fr) 340px;
  }

  .tv-screen__bar {
    display: flex;
    grid-column: 1 / -1;
    align-items: center;
    gap: var(--tv-space-3);
    min-width: 0;
    min-height: 56px;
    padding: 0 var(--tv-space-4);
    border-bottom: 1px solid var(--tv-border-glass);
  }

  .tv-screen__bar :global(h1) {
    margin: 0;
    font-size: var(--tv-size-base);
  }

  .tv-screen__bar :global(.tv-screen__space) {
    margin-left: auto;
  }

  .tv-screen__work {
    position: relative;
    min-width: 0;
    min-height: 0;
    overflow: auto;
  }

  .tv-screen__details {
    /* what is hidden for the eye stays inside, not below the window */
    position: relative;
    min-width: 0;
    min-height: 0;
    overflow: auto;
    border-left: 1px solid var(--tv-border-glass);
  }

  [data-region]:focus-visible {
    outline-offset: -2px;
  }

  @media (max-width: 820px) {
    .tv-screen,
    .tv-screen[data-details="true"] {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: auto;
      grid-auto-rows: max-content;
      align-content: start;
      overflow-y: auto;
    }

    .tv-screen__bar {
      position: sticky;
      top: 0;
      z-index: 4;
      gap: var(--tv-space-2);
      padding: 0 var(--tv-space-3);
      background: var(--tv-surface-base);
    }

    .tv-screen__work {
      overflow: visible;
    }

    .tv-screen__details {
      overflow: visible;
      border-left: 0;
      border-top: 1px solid var(--tv-border-glass);
    }
  }
</style>
