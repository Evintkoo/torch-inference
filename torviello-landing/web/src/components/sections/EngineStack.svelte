<!-- Copyright (c) 2026 Torviello. -->
<!-- TD-02: the hero's exploded engine. It redraws only on input and during a
     560 ms user-triggered transition; reduced motion jumps to the target. -->
<script lang="ts">
  import { logoMark } from "../../lib/brand";
  import { drawEngine, SCENE_HEIGHT, SCENE_WIDTH } from "../../lib/engine-scene";

  let canvas: HTMLCanvasElement | undefined;
  let assembled = $state(false);
  let yaw = 0.62;
  let gap = 1;
  let mark: HTMLImageElement | null = null;
  let frame = 0;
  let dragX: number | null = null;

  function draw(): void {
    const context = canvas?.getContext("2d");
    if (context) drawEngine(context, yaw, gap, mark);
  }

  function tween(toYaw: number, toGap: number): void {
    cancelAnimationFrame(frame);
    const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
    const start = performance.now();
    const fromYaw = yaw;
    const fromGap = gap;
    const tick = (now: number): void => {
      const u = reduced ? 1 : Math.min(1, (now - start) / 560);
      const eased = u * u * (3 - 2 * u);
      yaw = fromYaw + (toYaw - fromYaw) * eased;
      gap = fromGap + (toGap - fromGap) * eased;
      draw();
      if (u < 1) frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
  }

  function toggle(): void {
    assembled = !assembled;
    tween(yaw, assembled ? 0 : 1);
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    event.preventDefault();
    tween(yaw + (event.key === "ArrowRight" ? 0.45 : -0.45), assembled ? 0 : 1);
  }

  function onpointermove(event: PointerEvent): void {
    if (dragX === null) return;
    cancelAnimationFrame(frame);
    yaw += (event.clientX - dragX) / 130;
    dragX = event.clientX;
    draw();
  }

  $effect(() => {
    draw();
    // The official mark (torviello-design), painted onto the cover once decoded.
    const image = new Image();
    image.onload = () => {
      mark = image;
      draw();
    };
    image.src = `data:image/svg+xml,${encodeURIComponent(logoMark.replace("<svg", '<svg width="270" height="270"'))}`;
    return () => cancelAnimationFrame(frame);
  });
</script>

<div class="tv-engine">
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_no_noninteractive_tabindex (arrow keys rotate the drawing) -->
  <canvas
    class="tv-engine__canvas"
    bind:this={canvas}
    width={SCENE_WIDTH}
    height={SCENE_HEIGHT}
    tabindex="0"
    aria-label="Conceptual software layers: local API, model runtime, host. Drag or use the left and right arrow keys to rotate."
    onpointerdown={(event) => {
      dragX = event.clientX;
      canvas?.setPointerCapture(event.pointerId);
    }}
    {onpointermove}
    onlostpointercapture={() => (dragX = null)}
    {onkeydown}
  ></canvas>
  <p class="tv-engine__layers">API / Model runtime / Host</p>
  <div class="tv-engine__controls">
    <button type="button" class="tv-engine__rotate" onclick={() => tween(yaw + Math.PI / 2, assembled ? 0 : 1)}>Rotate</button>
    <button type="button" class="tv-engine__toggle" aria-pressed={assembled} onclick={toggle}>
      {assembled ? "Separate layers" : "Assemble"}
    </button>
  </div>
</div>

<style>
  .tv-engine {
    min-width: 0;
    text-align: center;
  }

  .tv-engine__canvas {
    display: block;
    width: 100%;
    height: auto;
    cursor: grab;
    touch-action: pan-y;
  }

  .tv-engine__canvas:active {
    cursor: grabbing;
  }

  .tv-engine__layers {
    margin: 0 auto;
    color: var(--tv-text-muted);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-xs);
    text-transform: uppercase;
  }

  .tv-engine__controls {
    display: flex;
    justify-content: center;
    gap: var(--tv-space-6);
  }

  .tv-engine__controls button {
    min-height: 44px;
    padding: 0 var(--tv-space-3);
    border: 0;
    background: none;
    color: var(--tv-text-primary);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-sm);
    cursor: pointer;
  }

  .tv-engine__controls button:hover {
    color: var(--tv-action-primary);
  }
</style>
