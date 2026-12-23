<!-- Copyright (c) 2026 Torviello. -->
<!-- Landing redesign T1 (ticket 0041): the page shell. The nav renders once at
     the template level in a sticky wrapper (LP-01) — the hero does not own
     it. The template carries the skip link, the main landmark, and the footer
     slot; sections render unboxed on the canvas. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    nav: Snippet;
    children: Snippet;
    footer: Snippet;
    /** Sections run edge to edge and own their rail (the website design). */
    flush?: boolean;
  }

  let { nav, children, footer, flush = false }: Props = $props();
</script>

<div class="tv-template" id="top">
  <a class="tv-skip-link" href="#main">Skip to content</a>
  <div class="tv-topnav">
    {@render nav()}
  </div>
  <main class="tv-template__main" id="main">
    <div class="tv-canvas" data-flush={flush}>
      {@render children()}
    </div>
  </main>
  <div class="tv-template__footer">
    {@render footer()}
  </div>
</div>

<style>
  /* LP3-14: the landing page sits on the near-black canvas */
  .tv-template {
    --tv-surface-base: var(--tv-surface-canvas);
    background: var(--tv-surface-canvas);
  }

  /* The design's flat bar: it scrolls with the page. */
  .tv-topnav {
    position: relative;
    z-index: 20;
  }

  /* Sections breathe on the unboxed canvas */
  .tv-canvas {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-section);
    max-width: 1600px;
    margin: 0 auto;
    padding: 0 var(--tv-space-3) var(--tv-space-16);
  }

  .tv-canvas[data-flush="true"] {
    gap: 0;
    max-width: none;
    padding: 0;
  }

  .tv-canvas[data-flush="true"] > :global(*) {
    max-width: none;
  }

  .tv-template__main {
    display: block;
  }

  /* LP-12 content rail (ticket 0049): every section after the full-bleed hero
     shares the floating nav's 1200px rail. Anchored sections stop clear of the
     sticky nav (F-01, rule 9). */
  .tv-canvas > :global(*) {
    box-sizing: border-box;
    width: 100%;
    max-width: 1200px;
    justify-self: center;
    scroll-margin-top: calc(var(--tv-space-16) + var(--tv-space-12));
  }

  .tv-template__footer {
    border-top: 1px solid var(--tv-border-glass);
  }

  /* Skip link: hidden until keyboard focus brings it on screen (rule 11) */
  .tv-skip-link {
    position: absolute;
    top: var(--tv-space-2);
    left: var(--tv-space-2);
    z-index: 30;
    padding: var(--tv-space-2) var(--tv-space-4);
    background: var(--tv-surface-raised);
    color: var(--tv-text-primary);
    border: 1px solid var(--tv-border-glass);
    border-radius: var(--tv-radius-control);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-sm);
    text-decoration: none;
    transform: translateY(-200%);
  }

  .tv-skip-link:focus-visible {
    transform: translateY(0);
  }

  /* Pages that do not run edge to edge sit on the bar's rail. */
  .tv-canvas:not([data-flush="true"]) {
    width: var(--tv-rail);
    padding-inline: 0;
  }
</style>
