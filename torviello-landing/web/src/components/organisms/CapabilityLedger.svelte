<!-- Copyright (c) 2026 Torviello. -->
<!-- Ticket 0052 (LP-03 superseded): the capability ledger — one row per
     engine route group with its status in words. Implemented means it runs in
     the non-production scaffold; specified means it is in the OpenAPI
     contract only. No performance claims. -->
<script lang="ts">
  import Icon from "../ui/Icon.svelte";

  let {
    rows,
    contractHref,
  }: {
    rows: { route: string; purpose: string; status: "implemented" | "specified" }[];
    contractHref: string;
  } = $props();
</script>

<section id="product" class="tv-ledger" aria-labelledby="tv-ledger-title">
  <div class="tv-ledger__head">
    <h2 class="tv-section__title" id="tv-ledger-title">What it serves.</h2>
    <p class="tv-ledger__legend">
      Implemented routes run in today's non-production scaffold. Routes marked
      in the contract are specified in the OpenAPI document and not yet built.
    </p>
    <a
      class="tv-button tv-button--ghost"
      href={contractHref}
      target="_blank"
      rel="noopener noreferrer"><Icon name="book-open" />Read the contract</a
    >
  </div>
  <ul class="tv-ledger__rows">
    {#each rows as row (row.route)}
      <li class="tv-ledger__row" data-status={row.status}>
        <code class="tv-ledger__route">{row.route}</code>
        <p class="tv-ledger__purpose">{row.purpose}</p>
        <p class="tv-ledger__status">{row.status === "implemented" ? "Implemented" : "In the contract"}</p>
      </li>
    {/each}
  </ul>
</section>
