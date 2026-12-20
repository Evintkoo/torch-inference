<!-- Copyright (c) 2026 Torviello. -->
<!-- Ticket 0052 (LP-03 superseded): the capability ledger — one row per
     engine route group with its status in words. Implemented means the engine
     serves it today (engine README); specified means it is in the OpenAPI
     contract only. No performance claims. -->
<script lang="ts">
  import type { Action, LedgerRow } from "../../content/types";
  import Button from "../ui/Button.svelte";

  const statusText = {
    implemented: "Implemented",
    specified: "In the contract",
  } as const satisfies Record<LedgerRow["status"], string>;

  let { rows, contract }: { rows: readonly LedgerRow[]; contract: Action } = $props();

  const implemented = $derived(rows.filter((row) => row.status === "implemented").length);
  const specified = $derived(rows.length - implemented);
</script>

<section id="product" class="tv-ledger" aria-labelledby="tv-ledger-title">
  <div class="tv-ledger__head">
    <h2 class="tv-section__title" id="tv-ledger-title">What it serves.</h2>
    <p class="tv-ledger__legend">
      Implemented routes are served by the engine today. Routes marked in the
      contract are specified in the OpenAPI document and not yet built.
    </p>
    <p class="tv-ledger__count" data-ledger-count>
      <strong>{implemented}</strong> of {rows.length} routes implemented{#if specified > 0}, {specified} in the contract{/if}.
    </p>
    <Button variant="ghost" {...contract} />
  </div>
  <ul class="tv-ledger__rows">
    {#each rows as row (row.route)}
      <li class="tv-ledger__row" data-status={row.status}>
        <code class="tv-ledger__route">{row.route}</code>
        <p class="tv-ledger__purpose">{row.purpose}</p>
        <p class="tv-ledger__status">{statusText[row.status]}</p>
      </li>
    {/each}
  </ul>
</section>

<style>
  .tv-ledger {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-8);
  }

  .tv-ledger__legend {
    margin: var(--tv-space-8) 0 var(--tv-space-6);
    max-width: 40ch;
    color: var(--tv-text-muted);
    line-height: 1.65;
  }

  .tv-ledger__count {
    margin: 0 0 var(--tv-space-6);
    color: var(--tv-text-muted);
    font-size: var(--tv-size-sm);
  }

  .tv-ledger__count strong {
    color: var(--tv-accent-secondary);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-base);
  }

  .tv-ledger__rows {
    margin: 0;
    padding: 0;
    list-style: none;
    border-top: 1px solid var(--tv-border-panel-strong);
  }

  .tv-ledger__row {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-2);
    padding: var(--tv-space-4) 0;
    border-bottom: 1px solid var(--tv-border-panel);
  }

  .tv-ledger__route {
    color: var(--tv-text-primary);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-sm);
    overflow-wrap: anywhere;
  }

  .tv-ledger__purpose {
    margin: 0;
    color: var(--tv-text-muted);
    font-size: var(--tv-size-ui);
    line-height: 1.5;
  }

  .tv-ledger__status {
    display: flex;
    align-items: center;
    gap: var(--tv-space-2);
    margin: 0;
    font-size: var(--tv-size-sm);
    white-space: nowrap;
  }

  .tv-ledger__status::before {
    content: "";
    box-sizing: border-box;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    border: 1px solid currentColor;
  }

  .tv-ledger__row[data-status="implemented"] .tv-ledger__status {
    color: var(--tv-accent-secondary);
  }

  .tv-ledger__row[data-status="implemented"] .tv-ledger__status::before {
    background: currentColor;
  }

  .tv-ledger__row[data-status="specified"] .tv-ledger__status,
  .tv-ledger__row[data-status="specified"] .tv-ledger__route {
    color: var(--tv-text-muted);
  }

  @media (min-width: 768px) {
    .tv-ledger__row {
      grid-template-columns: minmax(0, 5fr) minmax(0, 6fr) 9.5rem;
      gap: var(--tv-space-6);
      align-items: baseline;
    }

    .tv-ledger__status {
      justify-content: flex-end;
    }
  }

  @media (min-width: 1024px) {
    .tv-ledger {
      grid-template-columns: minmax(0, 4fr) minmax(0, 9fr);
      gap: var(--tv-space-16);
    }

    .tv-ledger__head {
      position: sticky;
      top: calc(var(--tv-space-16) + var(--tv-space-8));
      align-self: start;
    }
  }
</style>
