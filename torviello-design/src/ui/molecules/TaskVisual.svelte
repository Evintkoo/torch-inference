<!-- Copyright (c) 2026 Torviello. -->
<!-- A decorative input-to-output picture for one workload: what goes in on the
     left, what comes back on the right. The parts of the input morph into the
     output when the picture scrolls into view, when the task changes and on
     hover. At rest, and always under reduced motion, both sides stand still. -->
<script lang="ts">
  import { untrack } from "svelte";

  import { morphAt } from "../../lib/morph";
  import { boxes, lines, MIDDLE, OUT, piecesOf, ranks, wave, type Task } from "../../lib/task-pieces";

  let { task }: { task: Task } = $props();

  const DURATION = 1500;

  let svg: SVGSVGElement;
  /** Progress of the morph, 0 to 1; null at rest. */
  let progress = $state<number | null>(null);
  let seen = $state(false);
  let frame = 0;

  const pieces = $derived(piecesOf(task));
  const swing = $derived(Math.sin(Math.PI * (progress ?? 0)));

  const still = (): boolean =>
    typeof IntersectionObserver === "undefined" || matchMedia("(prefers-reduced-motion: reduce)").matches;

  function play(): void {
    if (still()) return;
    cancelAnimationFrame(frame);
    const start = performance.now();
    progress = 0;
    const tick = (now: number): void => {
      const t = Math.max(0, now - start) / DURATION;
      progress = t < 1 ? t : null;
      if (t < 1) frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
  }

  $effect(() => {
    if (still()) return;
    progress = 0; // the output waits for its first morph
    const watcher = new IntersectionObserver(([entry]) => {
      if (!entry?.isIntersecting) return;
      seen = true;
      watcher.disconnect();
    }, { threshold: 0.6 });
    watcher.observe(svg);
    return () => watcher.disconnect();
  });

  $effect(() => {
    void task;
    if (seen) untrack(play);
    return () => cancelAnimationFrame(frame);
  });
</script>

{#snippet picture(x: number)}
  <g transform="translate({x} 8)">
    <rect class="frame" width="132" height="80" rx="6" />
    <circle class="soft" cx="34" cy="24" r="9" />
    <path class="soft" d="M10 70 46 38 68 58 90 30 122 70Z" />
  </g>
{/snippet}

{#snippet sound(x: number)}
  <g data-part="wave">
    {#each wave as h, i (i)}<rect class="accent" x={x + i * 9} y={MIDDLE - h / 2} width="5" height={h} rx="2" />{/each}
  </g>
{/snippet}

{#snippet text(x: number)}
  <g data-part="text">
    {#each lines as w, i (i)}<rect class="soft" {x} y={16 + i * 19} width={w} height="7" rx="3.5" />{/each}
  </g>
{/snippet}

{#snippet input()}
  {#if task === "stt"}{@render sound(0)}
  {:else if task === "tts"}{@render text(0)}
  {:else}{@render picture(0)}{/if}
{/snippet}

{#snippet output()}
  {#if task === "classify"}
    <g data-part="ranks">
      {#each ranks as w, i (i)}<rect class={i === 0 ? "accent" : "soft"} x={OUT} y={16 + i * 19} width={w} height="9" rx="4.5" />{/each}
    </g>
  {:else if task === "detect"}
    {@render picture(OUT)}
    <g data-part="boxes">
      {#each boxes as box (box.x)}<rect class="box" {...box} rx="3" />{/each}
    </g>
  {:else if task === "stt"}{@render text(OUT)}
  {:else}{@render sound(OUT)}{/if}
{/snippet}

<svg
  class="tv-task-visual"
  viewBox="0 0 420 96"
  aria-hidden="true"
  data-task={task}
  bind:this={svg}
  onpointerenter={() => progress === null && play()}
>
  <g opacity={1 - 0.7 * swing}>{@render input()}</g>
  <path class="arrow" d="M196 38 208 48 196 58" transform="translate({5 * swing} 0)" />
  {#if progress === null}
    {@render output()}
  {:else}
    <g data-part="morph">
      {#each pieces as piece, i (i)}
        {@const shot = morphAt(piece, progress, i, pieces.length, MIDDLE)}
        <path
          class="piece"
          d={shot.d}
          opacity={shot.opacity}
          fill-opacity={shot.paint.fill}
          stroke-opacity={shot.paint.stroke}
          stroke-width={shot.paint.width}
          style:--accent="{100 * shot.paint.accent}%"
        />
      {/each}
    </g>
  {/if}
</svg>

<style>
  .tv-task-visual {
    display: block;
    width: 100%;
    height: 96px;
    margin: var(--tv-space-4) 0;
  }

  .frame {
    fill: none;
    stroke: currentColor;
    stroke-opacity: 0.35;
    stroke-width: 1.5;
  }

  .soft {
    fill: currentColor;
    fill-opacity: 0.35;
  }

  .accent {
    fill: var(--tv-action-primary);
  }

  .piece {
    color: color-mix(in srgb, var(--tv-action-primary) var(--accent), currentColor);
    fill: currentColor;
    stroke: currentColor;
  }

  .box,
  .arrow {
    fill: none;
    stroke: var(--tv-action-primary);
    stroke-width: 2.5;
  }
</style>
