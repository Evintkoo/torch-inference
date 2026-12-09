<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-17: grouped horizontal bars. Zero baseline, one shared scale, direct
     text labels per row (the text rows are the accessible data; the SVG is the
     picture), run min-max as whiskers, a hatch pattern as the secondary encoding
     for rows withheld from comparison. The engine is orange; rivals share one
     neutral so identity never leans on a rainbow. -->
<script lang="ts">
  import type { Outcome } from "../../content/benchmark-derive";
  import OutcomeBadge from "./OutcomeBadge.svelte";

  export interface BarRow {
    id: string;
    label: string;
    value: number;
    text: string;
    tone: "engine" | "rival" | "withheld";
    /** Run minimum and maximum, drawn as a whisker. */
    lo?: number;
    hi?: number;
    note?: string;
  }
  export interface BarGroup {
    heading: string;
    outcome?: Outcome;
    rows: readonly BarRow[];
  }

  interface Props {
    title: string;
    description: string;
    groups: readonly BarGroup[];
    /** Unique prefix for SVG ids. */
    uid: string;
  }

  let { title, description, groups, uid }: Props = $props();

  const max = $derived(
    Math.max(1e-9, ...groups.flatMap((g) => g.rows.map((r) => Math.max(r.value, r.hi ?? 0)))),
  );
  const pct = (n: number): string => `${Math.round((n / max) * 10000) / 100}%`;
</script>

<figure class="tv-bars" aria-labelledby="{uid}-cap">
  <figcaption class="tv-bars__caption" id="{uid}-cap">{title}</figcaption>
  <p class="tv-bars__desc">{description}</p>
  {#each groups as group, g (group.heading)}
    <div class="tv-bars__group">
      <div class="tv-bars__group-head">
        <p class="tv-bars__group-title">{group.heading}</p>
        {#if group.outcome}<OutcomeBadge outcome={group.outcome} />{/if}
      </div>
      <ul class="tv-bars__list">
        {#each group.rows as row (row.id)}
          <li class="tv-bars__row" data-tone={row.tone}>
            <div class="tv-bars__labels">
              <span class="tv-bars__label">{row.label}</span>
              <span class="tv-bars__value">{row.text}</span>
            </div>
            <svg class="tv-bars__svg" width="100%" height="18" aria-hidden="true" focusable="false">
              <title>{row.label}: {row.text}</title>
              {#if row.tone === "withheld"}
                <defs>
                  <pattern id="{uid}-hatch-{g}-{row.id}" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
                    <rect width="6" height="6" class="tv-bars__hatch-bg" />
                    <line x1="0" y1="0" x2="0" y2="6" class="tv-bars__hatch-line" />
                  </pattern>
                </defs>
              {/if}
              <rect class="tv-bars__track" x="0%" y="7" width="100%" height="4" rx="2" />
              <rect
                class="tv-bars__bar"
                data-tone={row.tone}
                x="0%"
                y="3"
                width={pct(row.value)}
                height="12"
                rx="4"
                fill={row.tone === "withheld" ? `url(#${uid}-hatch-${g}-${row.id})` : undefined}
              />
              {#if row.lo !== undefined && row.hi !== undefined}
                <line class="tv-bars__whisker" x1={pct(row.lo)} x2={pct(row.hi)} y1="9" y2="9" />
                <line class="tv-bars__whisker" x1={pct(row.lo)} x2={pct(row.lo)} y1="3" y2="15" />
                <line class="tv-bars__whisker" x1={pct(row.hi)} x2={pct(row.hi)} y1="3" y2="15" />
              {/if}
              <line class="tv-bars__zero" x1="0" x2="0" y1="0" y2="18" />
            </svg>
            {#if row.note}<p class="tv-bars__note">{row.note}</p>{/if}
          </li>
        {/each}
      </ul>
    </div>
  {/each}
</figure>

<style>
  .tv-bars {
    margin: 0;
  }

  .tv-bars__caption {
    color: var(--tv-text-primary);
    font-size: var(--tv-size-body);
    font-weight: var(--tv-weight-semibold);
  }

  .tv-bars__desc {
    margin: var(--tv-space-1) 0 var(--tv-space-4);
    color: var(--tv-text-muted);
    font-size: var(--tv-size-label);
  }

  .tv-bars__group + .tv-bars__group {
    margin-top: var(--tv-space-6);
  }

  .tv-bars__group-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--tv-space-2) var(--tv-space-4);
    padding-bottom: var(--tv-space-2);
    border-bottom: 1px solid var(--tv-border-panel-strong);
  }

  .tv-bars__group-title {
    margin: 0;
    color: var(--tv-text-primary);
    font-size: var(--tv-size-label);
    font-weight: var(--tv-weight-semibold);
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }

  .tv-bars__list {
    display: grid;
    gap: var(--tv-space-3);
    margin: var(--tv-space-3) 0 0;
    padding: 0;
    list-style: none;
  }

  .tv-bars__labels {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: 0 var(--tv-space-4);
  }

  .tv-bars__label {
    color: var(--tv-text-primary);
    font-size: var(--tv-size-label);
  }

  .tv-bars__row[data-tone="engine"] .tv-bars__label {
    font-weight: var(--tv-weight-semibold);
  }

  .tv-bars__value {
    color: var(--tv-text-primary);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-label);
  }

  .tv-bars__svg {
    display: block;
    overflow: visible;
  }

  .tv-bars__track {
    fill: var(--tv-border-panel);
  }

  .tv-bars__bar[data-tone="engine"] {
    fill: var(--tv-action-primary);
  }

  .tv-bars__bar[data-tone="rival"] {
    fill: color-mix(in srgb, var(--tv-text-primary) 45%, var(--tv-surface-base));
  }

  .tv-bars__bar[data-tone="withheld"] {
    stroke: var(--tv-text-muted);
    stroke-dasharray: 3 2;
  }

  .tv-bars__hatch-bg {
    fill: var(--tv-surface-base);
  }

  .tv-bars__hatch-line {
    stroke: var(--tv-text-muted);
    stroke-width: 2;
  }

  .tv-bars__whisker {
    stroke: var(--tv-text-primary);
    stroke-width: 2;
  }

  .tv-bars__zero {
    stroke: var(--tv-text-muted);
    stroke-width: 1;
  }

  .tv-bars__note {
    margin: var(--tv-space-1) 0 0;
    color: var(--tv-text-muted);
    font-size: var(--tv-size-small);
  }
</style>
