<!-- Copyright (c) 2026 Torviello. -->
<!-- Ticket 0052 (LP-13): four contract facts as large statements, each with
     its evidence, in one row from 1024px. No photograph: the statements and
     their evidence are the content. -->
<script lang="ts">
  import type { Guarantee } from "../../content/types";

  let { items }: { items: readonly Guarantee[] } = $props();
</script>

<section class="tv-guarantees" aria-labelledby="tv-guarantees-title">
  <h2 class="tv-section__title" id="tv-guarantees-title">Local by default.</h2>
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
    gap: var(--tv-space-8);
  }

  .tv-guarantees__list {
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
    font-size: var(--tv-size-lg);
    text-wrap: balance;
    font-weight: var(--tv-weight-semibold);
    letter-spacing: -0.03em;
    line-height: 1.1;
  }

  .tv-guarantees__item dd {
    margin: 0;
    max-width: 30ch;
    color: var(--tv-text-muted);
    font-size: var(--tv-size-ui);
    line-height: 1.55;
  }

  @media (min-width: 640px) {
    .tv-guarantees__list {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: var(--tv-space-8) var(--tv-space-6);
    }
  }

  @media (min-width: 1024px) {
    .tv-guarantees__list {
      grid-template-columns: repeat(4, minmax(0, 1fr));
      gap: var(--tv-space-6);
    }
  }
</style>
