<!-- Copyright (c) 2026 Torviello. -->
<!-- TD-02: the hero's exploded engine. It spins by itself and follows a drag;
     assembling powers up its light. Off screen it stops; under reduced motion it
     only redraws on input. -->
<script lang="ts">
  import TextButton from "@torviello/design/src/ui/atoms/TextButton.svelte";
  import { logoMark } from "@torviello/design/brand/logo-mark";
  import { assembleGap, IMPACT, WIND_UP } from "../../lib/engine-light";
  import { drawEngine, SCENE_HEIGHT, SCENE_WIDTH } from "../../lib/engine-scene";

  const SPIN = 0.22; // radians per second
  const SEPARATE = 900; // ms to come apart
  const FLASH = 1300; // ms of blast after the layers meet

  let canvas: HTMLCanvasElement | undefined;
  let assembled = $state(false);
  let yaw = 0.62;
  let gap = 1;
  let speed = SPIN;
  let paused = false;
  let visible = true;
  let mark: HTMLImageElement | null = null;
  let frame = 0;
  let last = 0;
  let clock = 0; // seconds of light animation; stands still while paused
  let change = { from: 1, start: -Infinity };
  let drag: { x: number; at: number } | null = null;

  const still = (): boolean => matchMedia("(prefers-reduced-motion: reduce)").matches;

  function draw(now = performance.now()): void {
    const context = canvas?.getContext("2d");
    if (!context) return;
    const since = now - change.start;
    const blow = assembled && !still();
    const flash = blow ? (since - IMPACT) / FLASH : 0;
    drawEngine(context, yaw, gap, mark, clock, flash, blow && since < IMPACT ? since / WIND_UP : 0);
    // the drawing takes the hit: a punch and a shake that die out
    const hit = flash > 0 && flash < 0.45 ? (1 - flash / 0.45) ** 2 : 0;
    canvas!.style.transform = hit
      ? `translate(${(9 * hit * Math.sin(since / 11)).toFixed(1)}px, ${(13 * hit * Math.cos(since / 17)).toFixed(1)}px) scale(${(1 + 0.07 * hit).toFixed(3)})`
      : "";
  }

  function tick(now: number): void {
    const seconds = Math.min(0.05, Math.max(0, (now - last) / 1000));
    last = now;
    if (assembled) gap = assembleGap(now - change.start, change.from);
    else {
      const u = Math.min(1, (now - change.start) / SEPARATE);
      gap = change.from + (1 - change.from) * u * u * (3 - 2 * u);
    }
    if (!paused) clock += seconds;
    if (!drag && !paused) {
      yaw += speed * seconds;
      speed += (SPIN - speed) * Math.min(1, seconds * 2); // a flick settles back
    }
    draw(now);
    frame = visible && !still() ? requestAnimationFrame(tick) : 0;
  }

  function run(): void {
    if (still()) {
      gap = assembled ? 0 : 1;
      draw();
    } else if (!frame) {
      last = performance.now();
      frame = requestAnimationFrame(tick);
    }
  }

  function toggle(): void {
    change = { from: gap, start: performance.now() };
    assembled = !assembled;
    run();
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key === " ") paused = !paused;
    else if (event.key === "ArrowLeft") yaw -= 0.45;
    else if (event.key === "ArrowRight") yaw += 0.45;
    else return;
    event.preventDefault();
    draw();
  }

  function onpointermove(event: PointerEvent): void {
    if (!drag) return;
    const turn = (event.clientX - drag.x) / 130;
    yaw += turn;
    speed = Math.max(-6, Math.min(6, (turn * 1000) / Math.max(8, event.timeStamp - drag.at)));
    drag = { x: event.clientX, at: event.timeStamp };
    draw();
  }

  $effect(() => {
    run();
    const watcher =
      typeof IntersectionObserver === "undefined" || !canvas
        ? null
        : new IntersectionObserver(([entry]) => {
            visible = entry?.isIntersecting ?? true;
            if (visible) run();
          });
    if (canvas) watcher?.observe(canvas);
    // The official mark (torviello-design), painted onto the cover once decoded.
    const image = new Image();
    image.onload = () => {
      mark = image;
      draw();
    };
    image.src = `data:image/svg+xml,${encodeURIComponent(logoMark.replace("<svg", '<svg width="270" height="270"'))}`;
    return () => {
      watcher?.disconnect();
      cancelAnimationFrame(frame);
      frame = 0;
    };
  });
</script>

<div class="tv-engine">
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_no_noninteractive_tabindex (drag and arrow keys rotate the drawing) -->
  <canvas
    class="tv-engine__canvas"
    bind:this={canvas}
    width={SCENE_WIDTH}
    height={SCENE_HEIGHT}
    tabindex="0"
    aria-label="Conceptual software layers: local API, model runtime, host. It spins by itself: drag or use the arrow keys to turn it, space to pause."
    onpointerdown={(event) => {
      drag = { x: event.clientX, at: event.timeStamp };
      speed = 0;
      canvas?.setPointerCapture(event.pointerId);
    }}
    {onpointermove}
    onlostpointercapture={(event) => {
      if (drag && event.timeStamp - drag.at > 120) speed = 0; // held still, so no flick
      drag = null;
    }}
    {onkeydown}
  ></canvas>
  <p class="tv-engine__layers tv-type-meta">API / Model runtime / Host</p>
  <div class="tv-engine__controls">
    <TextButton tone="plain" class="tv-engine__toggle" aria-pressed={assembled} onclick={toggle}>
      {assembled ? "Separate layers" : "Assemble"}
    </TextButton>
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
  }

  .tv-engine__controls {
    display: flex;
    justify-content: center;
    gap: var(--tv-space-6);
  }
</style>
