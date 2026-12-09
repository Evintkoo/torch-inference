<!-- Copyright (c) 2026 Torviello. -->
<!-- Ticket 0052 (LP-13): four contract facts as large statements, each with
     its evidence. Ticket 0071 (LP-18): from 1024px the statements sit beside
     a portrait crop of the photograph. -->
<script lang="ts">
  import type { Guarantee, Picture as PictureData } from "../../content/types";
  import Picture from "../ui/Picture.svelte";

  let { items, picture }: { items: readonly Guarantee[]; picture: PictureData } = $props();
</script>

<section class="tv-guarantees" aria-labelledby="tv-guarantees-title">
  <h2 class="tv-section__title" id="tv-guarantees-title">Local by default.</h2>
  <figure class="tv-guarantees__visual">
    <Picture {picture} sizes="(min-width: 1200px) 1200px, 100vw" />
  </figure>
  <dl class="tv-guarantees__list">
    {#each items as item (item.statement)}
      <div class="tv-guarantees__item">
        <dt>{item.statement}</dt>
        <dd>{item.evidence}</dd>
      </div>
    {/each}
  </dl>
</section>

<style>
  .tv-guarantees {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-areas: "title" "visual" "list";
    gap: var(--tv-space-8);
  }

  .tv-guarantees > .tv-section__title {
    grid-area: title;
  }

  /* LP-16: a graded licensed photograph in a reserved aspect-ratio slot */
  .tv-guarantees__visual {
    grid-area: visual;
    aspect-ratio: 2 / 1;
    margin: 0;
    overflow: hidden;
    border: 1px solid var(--tv-border-panel);
    border-radius: var(--tv-radius-card);
    background: var(--tv-surface-canvas);
  }

  .tv-guarantees__list {
    grid-area: list;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-8);
    margin: 0;
  }

  .tv-guarantees__item {
    padding-top: var(--tv-space-4);
    border-top: 1px solid var(--tv-border-panel-strong);
  }

  .tv-guarantees__item dt {
    margin: 0 0 var(--tv-space-3);
    color: var(--tv-text-primary);
    font-size: clamp(24px, 2.4vw, 32px);
    font-weight: var(--tv-weight-semibold);
    letter-spacing: -0.03em;
    line-height: 1.1;
  }

  .tv-guarantees__item dd {
    margin: 0;
    max-width: 30ch;
    color: var(--tv-text-muted);
    font-size: 15px;
    line-height: 1.55;
  }

  @media (min-width: 640px) {
    .tv-guarantees__list {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: var(--tv-space-8) var(--tv-space-6);
    }
  }

  @media (min-width: 768px) {
    .tv-guarantees__visual {
      aspect-ratio: 3 / 1;
    }
  }

  /* LP-18: the statements read as a block beside the photograph, so this
     section does not repeat the title / wide image / columns stack */
  @media (min-width: 1024px) {
    .tv-guarantees {
      grid-template-columns: minmax(0, 7fr) minmax(0, 5fr);
      grid-template-rows: auto 1fr;
      grid-template-areas:
        "title visual"
        "list visual";
      gap: var(--tv-space-12) var(--tv-space-16);
    }

    .tv-guarantees__visual {
      aspect-ratio: auto;
      min-height: 420px;
    }

    .tv-guarantees__list {
      align-content: end;
      gap: var(--tv-space-12) var(--tv-space-8);
    }
  }
</style>
