<!-- Copyright (c) 2026 Torviello. -->
<!-- One series over time, as inline SVG. The axis runs from the lowest reading,
     or from zero when asked, to the highest; a missing reading is a gap. Screen
     readers get the same facts as one sentence. -->
<script lang="ts">
  import type { ChartPoint } from "../../types";

  interface Props {
    title: string;
    unit: string;
    /** In time order. */
    points: readonly ChartPoint[];
    /** Height of the plot in pixels. */
    height?: number;
    /** The axis starts at zero, for counts and durations. */
    zero?: boolean;
    /** How a time is written; the reader's own way without it. */
    clock?: (at: number) => string;
  }

  let { title, unit, points, height = 160, zero = false, clock = (at: number) => new Date(at).toLocaleTimeString() }: Props = $props();

  const known = (value: number | null): value is number => Number.isFinite(value);
  const amount = (value: number) => `${value.toLocaleString(undefined, { maximumFractionDigits: 2 })} ${unit}`.trim();

  const chart = $derived.by(() => {
    const values = points.map((p) => p.value).filter(known);
    if (values.length === 0) return null;
    // the lowest reading, and where the axis starts, which is not a reading
    const low = values.reduce((a, b) => Math.min(a, b));
    const floor = zero ? Math.min(0, low) : low;
    const high = values.reduce((a, b) => Math.max(a, b));
    const start = points[0]!.at;
    const end = points[points.length - 1]!.at;
    // 0..100 both ways; a span of zero sits in the middle
    const place = (part: number, whole: number) => (whole > 0 ? Math.round((part / whole) * 10000) / 100 : 50);

    const runs: string[][] = [[]];
    for (const { at, value } of points) {
      if (known(value)) runs[runs.length - 1]!.push(`${place(at - start, end - start)} ${place(high - value, high - floor)}`);
      else runs.push([]);
    }
    const drawn = runs.filter((run) => run.length > 0);
    // a reading with no neighbour is a line of no length, which its round end draws
    const path = (run: string[]) => (run.length === 1 ? `M${run[0]}h0` : `M${run.join("L")}`);
    return {
      count: values.length,
      at: points.find((p) => known(p.value))!.at,
      low,
      floor,
      high,
      start,
      end,
      line: drawn.map(path).join(""),
      dots: drawn.filter((run) => run.length === 1).map(path).join(""),
    };
  });

  const summary = $derived.by(() => {
    if (!chart) return `${title}: no readings yet.`;
    const { count, at, low, high, start, end } = chart;
    if (count === 1) return `${title}: 1 reading at ${clock(at)}: ${amount(low)}.`;
    const last = points[points.length - 1]!.value;
    const latest = known(last) ? amount(last) : "reading missing";
    const gaps = count < points.length ? " Some readings are missing." : "";
    return `${title}: ${count} readings from ${clock(start)} to ${clock(end)}. Lowest ${amount(low)}, highest ${amount(high)}, latest ${latest}.${gaps}`;
  });
</script>

<figure class="tv-chart">
  <figcaption class="tv-size-sm tv-semibold">{title}</figcaption>
  {#if chart}
    <div class="tv-chart__grid tv-type-meta tv-mono" aria-hidden="true">
      <div class="tv-chart__values" data-flat={chart.floor === chart.high}>
        <span class="tv-chart__max">{amount(chart.high)}</span>
        {#if chart.floor !== chart.high}<span class="tv-chart__min">{amount(chart.floor)}</span>{/if}
      </div>
      <svg viewBox="0 0 100 100" preserveAspectRatio="none" width="100%" {height} focusable="false">
        <path class="tv-chart__axis" d="M0 0V100H100" />
        <path class="tv-chart__line" d={chart.line} />
        <path class="tv-chart__dots" d={chart.dots} />
      </svg>
      <div class="tv-chart__times" data-flat={chart.start === chart.end}>
        <span>{clock(chart.start)}</span>
        {#if chart.start !== chart.end}<span>{clock(chart.end)}</span>{/if}
      </div>
    </div>
  {:else}
    <p class="tv-chart__none tv-type-meta" style:height="{height}px" aria-hidden="true">No readings yet</p>
  {/if}
  <p class="tv-chart__summary">{summary}</p>
</figure>

<style>
  .tv-chart {
    position: relative;
    min-width: 0;
    margin: 0;
  }

  figcaption {
    margin-bottom: var(--tv-space-4);
  }

  .tv-chart__grid {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    column-gap: var(--tv-space-3);
    row-gap: var(--tv-space-2);
    line-height: var(--tv-leading-ui);
    font-variant-numeric: tabular-nums;
  }

  .tv-chart__values {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    align-items: flex-end;
    /* each label is centred on the height it names */
    margin-block: -0.5lh;
  }

  .tv-chart__values[data-flat="true"] {
    justify-content: center;
  }

  svg {
    display: block;
    overflow: visible;
    fill: none;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  path {
    vector-effect: non-scaling-stroke;
  }

  .tv-chart__axis {
    stroke: var(--tv-border-glass);
    stroke-width: 1;
  }

  .tv-chart__line {
    stroke: var(--tv-action-primary);
    stroke-width: 2;
  }

  .tv-chart__dots {
    stroke: var(--tv-action-primary);
    stroke-width: 6;
  }

  .tv-chart__times {
    display: flex;
    grid-column: 2;
    justify-content: space-between;
    gap: var(--tv-space-3);
  }

  .tv-chart__times[data-flat="true"] {
    justify-content: center;
  }

  .tv-chart__none {
    display: grid;
    place-content: center;
    max-width: none;
    margin: 0;
    border: 1px dashed var(--tv-border-glass);
    border-radius: var(--tv-radius-control);
  }

  .tv-chart__summary {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: 0;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
