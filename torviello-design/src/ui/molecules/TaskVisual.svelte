<!-- Copyright (c) 2026 Torviello. -->
<!-- A decorative input-to-output picture for one workload: what goes in on the
     left, what comes back on the right. -->
<script lang="ts">
  let { task }: { task: "classify" | "detect" | "stt" | "tts" } = $props();

  const wave = Array.from({ length: 19 }, (_, i) => Math.round(8 + 64 * Math.abs(Math.sin((i + 2) * 0.55) * Math.cos(i * 0.21))));
  const ranks = [168, 92, 54, 30];
  const lines = [156, 132, 168, 96];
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
    {#each wave as h, i (i)}<rect class="accent" x={x + i * 9} y={48 - h / 2} width="5" height={h} rx="2" />{/each}
  </g>
{/snippet}

{#snippet text(x: number)}
  <g data-part="text">
    {#each lines as w, i (i)}<rect class="soft" {x} y={16 + i * 19} width={w} height="7" rx="3.5" />{/each}
  </g>
{/snippet}

<svg class="tv-task-visual" viewBox="0 0 420 96" aria-hidden="true" data-task={task}>
  {#if task === "classify"}
    {@render picture(0)}
    <g data-part="ranks">
      {#each ranks as w, i (i)}<rect class={i === 0 ? "accent" : "soft"} x="234" y={16 + i * 19} width={w} height="9" rx="4.5" />{/each}
    </g>
  {:else if task === "detect"}
    {@render picture(0)}
    {@render picture(234)}
    <g data-part="boxes">
      <rect class="box" x="254" y="19" width="28" height="28" rx="3" />
      <rect class="box" x="296" y="34" width="54" height="50" rx="3" />
    </g>
  {:else if task === "stt"}
    {@render sound(0)}
    {@render text(234)}
  {:else}
    {@render text(0)}
    {@render sound(234)}
  {/if}
  <path class="arrow" d="M196 38 208 48 196 58" />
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

  .box,
  .arrow {
    fill: none;
    stroke: var(--tv-action-primary);
    stroke-width: 2.5;
  }
</style>
