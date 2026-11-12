<!-- Copyright (c) 2026 Torviello. -->
<!-- Ticket 0052 (LP-13): four contract facts as large statements, each with
     its evidence. -->
<script lang="ts">
  let { items }: { items: { statement: string; evidence: string }[] } = $props();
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
