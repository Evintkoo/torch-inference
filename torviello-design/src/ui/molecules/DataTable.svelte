<!-- Copyright (c) 2026 Torviello. -->
<!-- A real table. Where it is narrower than 36rem each row reads as a block and
     every value carries its column name. The first column names the row. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  import type { TableColumn } from "../../types";

  interface Props {
    /** Names the table. */
    caption: string;
    columns: readonly TableColumn[];
    rows: readonly Record<string, unknown>[];
    /** The field that tells rows apart. */
    rowKey: string;
    /** Said in place of the rows when there are none. */
    empty: string;
    /** Draws one value; without it the value is shown as text. */
    cell?: Snippet<[Record<string, unknown>, TableColumn]>;
    /** Stays a table however narrow and leaves out the minor columns there; the caption is for screen readers. */
    compact?: boolean;
    /** The key of the selected row. */
    selected?: unknown;
    /** A press anywhere in a row; a control in the row gives it to the keyboard. */
    onrow?: (row: Record<string, unknown>) => void;
  }

  let { caption, columns, rows, rowKey, empty, cell, compact = false, selected, onrow }: Props = $props();

  // Rows with a repeated or missing key are told apart by their place among
  // those, which keeps the list from failing on them.
  const keys = $derived.by(() => {
    const seen = new Map<unknown, number>();
    return rows.map((row) => {
      const key = row[rowKey];
      const nth = seen.get(key) ?? 0;
      seen.set(key, nth + 1);
      return key !== undefined && nth === 0 ? key : `\u0000${String(key)}:${nth}`;
    });
  });
</script>

<div class="tv-table" class:stacks={!compact} data-compact={compact || undefined}>
  <!-- The roles look redundant, but a browser may drop a table's meaning once
       CSS displays its parts as blocks. -->
  <!-- svelte-ignore a11y_no_redundant_roles -->
  <table role="table">
    <caption class="tv-size-md tv-semibold">{caption}</caption>
    <thead role="rowgroup">
      <tr role="row">
        {#each columns as column (column.key)}
          <th role="columnheader" scope="col" class="tv-type-meta" data-numeric={column.numeric} data-minor={column.minor}>{column.label}</th>
        {/each}
      </tr>
    </thead>
    <tbody role="rowgroup">
      {#each rows as row, n (keys[n])}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <tr role="row" aria-selected={onrow ? row[rowKey] === selected : undefined} onclick={onrow && (() => onrow(row))}>
          {#each columns as column, i (column.key)}
            <svelte:element this={i === 0 ? "th" : "td"} role={i === 0 ? "rowheader" : "cell"} scope={i === 0 ? "row" : undefined}
              class={column.numeric ? "tv-mono" : undefined} data-numeric={column.numeric} data-minor={column.minor}>
              <span class="tv-table__name" aria-hidden="true">{column.label}</span>
              <span class="tv-table__value">{#if cell}{@render cell(row, column)}{:else}{row[column.key] ?? ""}{/if}</span>
            </svelte:element>
          {/each}
        </tr>
      {:else}
        <tr role="row">
          <td role="cell" class="tv-table__empty tv-type-muted" colspan={columns.length}>{empty}</td>
        </tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  .tv-table {
    container-type: inline-size;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--tv-size-ui);
    line-height: var(--tv-leading-ui);
  }

  caption {
    margin-bottom: var(--tv-space-3);
    text-align: left;
  }

  th,
  td {
    padding: var(--tv-space-3) var(--tv-space-4) var(--tv-space-3) 0;
    border-bottom: 1px solid var(--tv-border-glass);
    font-weight: var(--tv-weight-regular);
    text-align: left;
    vertical-align: middle;
    overflow-wrap: anywhere;
  }

  th:last-child,
  td:last-child {
    padding-right: 0;
  }

  /* a column name stays on one line; long values are what wrap */
  thead th {
    overflow-wrap: normal;
  }

  tbody th {
    font-weight: var(--tv-weight-semibold);
  }

  [data-numeric="true"] {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  /* a figure and its unit are one thing */
  td[data-numeric="true"],
  tbody th[data-numeric="true"] {
    white-space: nowrap;
  }

  .tv-table__name {
    display: none;
  }

  tbody tr[aria-selected] {
    cursor: pointer;
  }

  tbody tr[aria-selected]:hover {
    background: var(--tv-surface-glass);
  }

  tbody tr[aria-selected="true"] {
    background: var(--tv-surface-raised);
  }

  tr[aria-selected="true"] th:first-child {
    box-shadow: inset 3px 0 var(--tv-action-primary);
  }

  [data-compact] caption {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  [data-compact] th,
  [data-compact] td {
    height: var(--tv-space-12);
    padding: var(--tv-space-1) var(--tv-space-3);
    font-size: var(--tv-size-sm);
  }

  /* only the name that heads a row may wrap */
  [data-compact] td {
    white-space: nowrap;
  }

  [data-compact] thead th {
    height: var(--tv-space-8);
  }

  [data-compact] .tv-table__name {
    display: none;
  }

  @container (max-width: 34rem) {
    [data-compact] th,
    [data-compact] td {
      padding-inline: var(--tv-space-2);
    }

    [data-compact] [data-minor="first"] {
      display: none;
    }
  }

  @container (max-width: 24rem) {
    [data-compact] [data-minor] {
      display: none;
    }
  }

  @container (max-width: 36rem) {
    .stacks table,
    .stacks caption,
    .stacks tbody,
    .stacks tr {
      display: block;
    }

    /* the headers stay for screen readers */
    .stacks thead {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
      white-space: nowrap;
    }

    .stacks tr {
      padding: var(--tv-space-2) 0;
      border-bottom: 1px solid var(--tv-border-glass);
    }

    .stacks tbody th,
    .stacks tbody td {
      display: grid;
      grid-template-columns: minmax(0, 2fr) minmax(0, 3fr);
      align-items: center;
      gap: var(--tv-space-3);
      padding: var(--tv-space-1) 0;
      border: 0;
    }

    /* stacked, a number lines up under the other values */
    .stacks tbody th,
    .stacks tbody td,
    .stacks tbody [data-numeric="true"] {
      text-align: left;
    }

    .stacks .tv-table__name {
      display: block;
      color: var(--tv-text-muted);
      font-family: var(--tv-font-sans);
      font-size: var(--tv-size-sm);
      font-weight: var(--tv-weight-regular);
    }

    .stacks .tv-table__empty {
      display: block;
    }
  }
</style>
