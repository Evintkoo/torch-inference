<!-- Copyright (c) 2026 Torviello. -->
<!-- Ticket 0052 (LP-05 superseded): three audience rows as a typographic
     list, one action each. Photographs share one brand grade. -->
<script lang="ts">
  import type { Audience } from "../../content/types";
  import Button from "../ui/Button.svelte";
  import Picture from "../ui/Picture.svelte";

  let { rows }: { rows: readonly Audience[] } = $props();
</script>

<section id="use-cases" class="tv-audiences" aria-labelledby="tv-audiences-title">
  <h2 class="tv-section__title" id="tv-audiences-title">Start where you are.</h2>
  <ul class="tv-audiences__list">
    {#each rows as row (row.name)}
      <li class="tv-audience">
        <figure class="tv-audience__photo">
          <Picture picture={row.picture} sizes="(min-width: 900px) 224px, 100vw" />
        </figure>
        <div class="tv-audience__text">
          <p class="tv-audience__name">{row.name}</p>
          <p class="tv-audience__statement">{row.statement}</p>
          <p class="tv-audience__body">{row.body}</p>
        </div>
        <Button variant="ghost" {...row.action} />
      </li>
    {/each}
  </ul>
</section>

<style>
  .tv-audiences__list {
    margin: var(--tv-space-8) 0 0;
    padding: 0;
    list-style: none;
    border-top: 1px solid var(--tv-border-panel-strong);
  }

  .tv-audience {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-4);
    align-items: start;
    padding: var(--tv-space-8) 0;
    border-bottom: 1px solid var(--tv-border-panel);
  }

  /* LP-15: a fixed-ratio slot, so the photo never shifts the row; the text
     sits beside it, never over it, so no scrim is needed */
  .tv-audience__photo {
    aspect-ratio: 16 / 9;
    margin: 0;
    overflow: hidden;
    border: 1px solid var(--tv-border-panel);
    border-radius: var(--tv-radius-panel);
    background: var(--tv-surface-canvas);
  }

  /* One grade for all three photographs: mono, then a midnight-to-orange
     wash, so a screen, two faces and a skyline read as one set. */
  .tv-audience__photo {
    position: relative;
    isolation: isolate;
  }

  .tv-audience__photo :global(img) {
    filter: grayscale(1) contrast(1.08) brightness(0.92);
  }

  .tv-audience__photo::after {
    content: "";
    position: absolute;
    inset: 0;
    background: linear-gradient(
      135deg,
      color-mix(in srgb, var(--tv-surface-canvas) 70%, transparent),
      color-mix(in srgb, var(--tv-action-primary) 55%, transparent)
    );
    mix-blend-mode: color;
    pointer-events: none;
  }

  .tv-audience__name {
    margin: 0 0 var(--tv-space-3);
    color: var(--tv-action-primary);
    font-size: var(--tv-size-label);
  }

  .tv-audience__statement {
    margin: 0 0 var(--tv-space-3);
    color: var(--tv-text-primary);
    font-size: clamp(28px, 3.6vw, 44px);
    font-weight: var(--tv-weight-semibold);
    letter-spacing: -0.035em;
    line-height: 1.05;
  }

  .tv-audience__body {
    margin: 0;
    max-width: 48ch;
    color: var(--tv-text-muted);
    line-height: 1.6;
  }

  .tv-audience :global(.tv-button) {
    justify-self: start;
  }

  @media (min-width: 900px) {
    .tv-audience :global(.tv-button) {
      justify-self: end;
    }
  }

  @media (min-width: 900px) {
    .tv-audience {
      grid-template-columns: 14rem minmax(0, 1fr) 11.5rem;
      gap: var(--tv-space-8);
      align-items: center;
    }

    .tv-audience__photo {
      aspect-ratio: 4 / 3;
    }
  }
</style>
