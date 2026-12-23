<!-- Copyright (c) 2026 Torviello. -->
<!-- LP3-12 (ticket 0081): operations: how to check a running engine and what
     is verified per platform. LP-13: four contract facts as large statements, each with
     its evidence, in one row from 1024px. No photograph: the statements and
     their evidence are the content. -->
<script lang="ts">
  import type { Guarantee, OperatorCheck, PlatformEvidence } from "../../content/types";

  interface Props {
    items: readonly Guarantee[];
    checks: readonly OperatorCheck[];
    platforms: readonly PlatformEvidence[];
  }

  let { items, checks, platforms }: Props = $props();
</script>

<section class="tv-guarantees" id="operations" aria-labelledby="tv-guarantees-title">
  <h2 class="tv-section__title" id="tv-guarantees-title">Local by default.</h2>
  <dl class="tv-guarantees__list">
    {#each items as item (item.statement)}
      <div class="tv-guarantees__item">
        <dt>{item.statement}</dt>
        <dd>{item.evidence}</dd>
      </div>
    {/each}
  </dl>
  <table class="tv-ops">
    <caption class="tv-ops__caption">Running it: what an operator asks, and where the engine answers.</caption>
    <tbody>
      {#each checks as check (check.signal)}
        <tr class="tv-ops__row">
          <th scope="row">{check.question}</th>
          <td><code>{check.signal}</code></td>
          <td>{check.answer}</td>
        </tr>
      {/each}
    </tbody>
  </table>
  <table class="tv-ops">
    <caption class="tv-ops__caption">What has been verified on each platform, and what has not.</caption>
    <tbody>
      {#each platforms as row (row.platform)}
        <tr class="tv-ops__row" data-platform={row.platform}>
          <th scope="row">{row.platform}</th>
          <td>{row.built}</td>
          <td class="tv-ops__state" data-state={row.state}>{row.started}</td>
        </tr>
      {/each}
    </tbody>
  </table>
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

  .tv-ops {
    display: block;
    width: 100%;
    border-collapse: collapse;
    font-size: var(--tv-size-ui);
    line-height: var(--tv-leading-ui);
  }

  .tv-ops tbody {
    display: block;
  }

  .tv-ops__caption {
    display: block;
    padding: var(--tv-space-4) 0 var(--tv-space-3);
    color: var(--tv-text-primary);
    font-size: var(--tv-size-md);
    font-weight: var(--tv-weight-semibold);
    text-align: left;
  }

  .tv-ops__row {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-1);
    padding: var(--tv-space-4) 0;
    border-top: 1px solid var(--tv-border-panel);
  }

  .tv-ops__row th,
  .tv-ops__row td {
    padding: 0;
    text-align: left;
    color: var(--tv-text-muted);
    font-weight: var(--tv-weight-regular);
  }

  .tv-ops__row th {
    color: var(--tv-text-primary);
    font-weight: var(--tv-weight-semibold);
  }

  .tv-ops code {
    color: var(--tv-accent-secondary);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-sm);
  }

  .tv-ops__row td.tv-ops__state[data-state="verified"] {
    color: var(--tv-accent-secondary);
  }

  .tv-ops__row td.tv-ops__state[data-state="open"] {
    color: var(--tv-accent-orange-light);
  }

  @media (min-width: 768px) {
    .tv-ops__row {
      grid-template-columns: minmax(0, 3fr) minmax(0, 4fr) minmax(0, 6fr);
      gap: var(--tv-space-6);
    }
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
