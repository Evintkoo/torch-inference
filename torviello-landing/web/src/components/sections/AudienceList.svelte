<!-- Copyright (c) 2026 Torviello. -->
<!-- Ticket 0052 (LP-05 superseded): three audience rows as a typographic
     list, one action each. No photography. -->
<script lang="ts">
  import type { Audience } from "../../content/types";
  import Button from "../ui/Button.svelte";

  let { rows }: { rows: readonly Audience[] } = $props();
</script>

<section id="use-cases" class="tv-audiences" aria-labelledby="tv-audiences-title">
  <h2 class="tv-section__title" id="tv-audiences-title">Start where you are.</h2>
  <ul class="tv-audiences__list">
    {#each rows as row (row.name)}
      <li class="tv-audience">
        <p class="tv-audience__name">{row.name}</p>
        <div class="tv-audience__text">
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

  .tv-audience__name {
    margin: 0;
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
      grid-template-columns: minmax(0, 2fr) minmax(0, 6fr) 11.5rem;
      gap: var(--tv-space-8);
      align-items: center;
    }
  }
</style>
