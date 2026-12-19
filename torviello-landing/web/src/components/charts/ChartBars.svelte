<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-21: one horizontal bar chart, hand-written SVG. Two layouts of the same data
     (labels left of the bars, and a stacked one for narrow screens) are drawn and the
     frame's width picks one, so text never shrinks below a readable size. Every bar
     carries its value as text; colour is never the only encoding. -->
<script lang="ts">
  import type { ChartData } from "../../content/benchmark-derive";
  import { layoutChart, type Layout } from "../../lib/chart-layout";

  let { uid, data }: { uid: string; data: ChartData } = $props();

  const wide = $derived(layoutChart({ scale: data.scale, ticks: data.ticks, groups: data.groups }, "wide"));
  const narrow = $derived(layoutChart({ scale: data.scale, ticks: data.ticks, groups: data.groups }, "narrow"));
  const scaleWords = $derived(data.scale.kind === "log" ? "log scale" : "linear scale from zero");
  const empty = $derived(wide.rows.length === 0);
</script>

{#snippet plot(l: Layout, id: string)}
  <svg
    class="tv-chart__svg"
    data-layout={l.mode}
    viewBox="0 0 {l.width} {l.height}"
    role="img"
    aria-labelledby="{uid}-title {uid}-finding"
    style:font-size="{l.fontSize}px"
  >
    <g class="tv-chart__grid">
      {#each l.ticks as t (t.label)}
        <line x1={t.x} x2={t.x} y1="0" y2={l.axisY} />
        <text x={t.x} y={l.axisY + 16} text-anchor="middle">{t.label}</text>
      {/each}
      <line class="tv-chart__axis" x1={l.plot.x0} x2={l.plot.x1} y1={l.axisY} y2={l.axisY} />
      <text class="tv-chart__unit" x={l.plot.x0} y={l.axisY + 36}>{data.unit}, {scaleWords}</text>
    </g>
    {#each l.groups as g (g.y)}
      <text class="tv-chart__group" x={l.mode === "wide" ? 0 : 8} y={g.y}>{g.heading}</text>
    {/each}
    {#each l.rows as r (id + r.id + r.barY)}
      <g class="tv-chart__row" data-tone={r.tone} data-row={r.id}>
        <text class="tv-chart__label" x={r.labelX} y={r.labelY} text-anchor={r.anchor}>{r.label}</text>
        {#if r.tag}<text class="tv-chart__tag" x={r.tagX} y={r.tagY} text-anchor={r.tagAnchor}>{r.tag}</text>{/if}
        <rect class="tv-chart__bar" x={r.x} y={r.barY} width={r.w} height={r.barH} rx="3" />
        {#if r.whisker}
          <g class="tv-chart__whisker">
            <line x1={r.whisker.x1} x2={r.whisker.x2} y1={r.whisker.y} y2={r.whisker.y} />
            <line x1={r.whisker.x1} x2={r.whisker.x1} y1={r.whisker.y - 5} y2={r.whisker.y + 5} />
            <line x1={r.whisker.x2} x2={r.whisker.x2} y1={r.whisker.y - 5} y2={r.whisker.y + 5} />
          </g>
        {/if}
        <text class="tv-chart__value" x={r.textX} y={r.textY}>{r.text}</text>
      </g>
    {/each}
  </svg>
{/snippet}

<figure class="tv-chart" data-chart data-scale={data.scale.kind} data-empty={empty}>
  <figcaption class="tv-chart__caption">
    <span class="tv-chart__title" id="{uid}-title">{data.title}</span>
    <span class="tv-chart__scale">{scaleWords}</span>
  </figcaption>
  <p class="tv-chart__finding" id="{uid}-finding">{data.finding}</p>
  {#if !empty}
    <div class="tv-chart__frame">
      {@render plot(wide, "w")}
      {@render plot(narrow, "n")}
    </div>
  {/if}
  {#if data.note}<p class="tv-chart__note">{data.note}</p>{/if}
</figure>

<style>
  .tv-chart {
    min-width: 0;
    margin: 0;
  }

  .tv-chart__caption {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--tv-space-1) var(--tv-space-3);
  }

  .tv-chart__title {
    font-size: var(--tv-size-body);
    font-weight: var(--tv-weight-semibold);
  }

  .tv-chart__scale {
    padding: 1px var(--tv-space-2);
    border: 1px solid var(--tv-accent-secondary);
    border-radius: var(--tv-radius-control);
    color: var(--tv-accent-secondary);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-small);
  }

  .tv-chart__finding,
  .tv-chart__note {
    margin: var(--tv-space-2) 0 0;
    max-width: 70ch;
    color: var(--tv-text-muted);
    font-size: var(--tv-size-label);
    line-height: 1.6;
  }

  .tv-chart__frame {
    container-type: inline-size;
    margin-top: var(--tv-space-4);
  }

  .tv-chart__svg {
    display: block;
    width: 100%;
    height: auto;
    overflow: visible;
    font-family: var(--tv-font-sans);
  }

  .tv-chart__svg[data-layout="wide"] {
    display: none;
  }

  .tv-chart__svg[data-layout="narrow"] {
    max-width: 440px;
  }

  @container (min-width: 600px) {
    .tv-chart__svg[data-layout="wide"] {
      display: block;
    }

    .tv-chart__svg[data-layout="narrow"] {
      display: none;
    }
  }

  .tv-chart__grid line {
    stroke: var(--tv-border-panel);
  }

  .tv-chart__grid .tv-chart__axis {
    stroke: var(--tv-border-panel-strong);
  }

  .tv-chart__grid text {
    fill: var(--tv-text-muted);
    font-family: var(--tv-font-mono);
    font-size: 0.92em;
  }

  .tv-chart__grid .tv-chart__unit {
    font-family: var(--tv-font-sans);
  }

  .tv-chart__group {
    fill: var(--tv-text-primary);
    font-weight: var(--tv-weight-semibold);
  }

  .tv-chart__label {
    fill: var(--tv-text-primary);
  }

  .tv-chart__tag {
    fill: var(--tv-accent-secondary);
    font-size: 0.92em;
  }

  .tv-chart__value {
    fill: var(--tv-text-primary);
    font-family: var(--tv-font-mono);
  }

  .tv-chart__bar {
    fill: rgba(169, 185, 209, 0.46);
  }

  [data-tone="engine"] .tv-chart__bar {
    fill: var(--tv-action-primary);
  }

  [data-tone="engine"] .tv-chart__label {
    fill: var(--tv-accent-orange-light);
    font-weight: var(--tv-weight-semibold);
  }

  [data-tone="auth"] .tv-chart__bar {
    fill: var(--tv-accent-orange-light);
    fill-opacity: 0.5;
  }

  [data-tone="ceiling"] .tv-chart__bar {
    fill: none;
    stroke: var(--tv-text-muted);
    stroke-width: 1.5;
    stroke-dasharray: 5 3;
  }

  .tv-chart__whisker line {
    stroke: var(--tv-text-primary);
    stroke-width: 1.5;
  }

  .tv-chart__row text {
    paint-order: stroke;
  }
</style>
