<!-- Copyright (c) 2026 Torviello. -->
<!-- LP3-02..LP3-07 (ticket 0081): the exploded engine on a 2D canvas. Loaded
     on demand by the hero. Pointer: drag to turn, click a part to choose it.
     Keyboard: the range turns it, the button separates or assembles it, and the
     stage buttons under it choose a part. -->
<script lang="ts">
  import { DEFAULT_YAW, paint, partAt, project, type Palette, type View } from "../../lib/engine-draw";
  import { initialSpread, SEPARATE_MS, spreadAt } from "../../lib/engine-motion";

  interface Props {
    names: readonly string[];
    selected: number;
    onselect?: (part: number) => void;
  }

  let { names, selected, onselect }: Props = $props();

  let canvas = $state<HTMLCanvasElement | undefined>();
  let box = $state({ width: 0, height: 0 });
  let turn = $state(Math.round((DEFAULT_YAW * 180) / Math.PI));
  let separated = $state(true);
  let spread = $state(1);
  let palette = $state<Palette | undefined>();
  let reduced = false;
  let frame = 0;
  let drag: { x: number; turn: number; moved: boolean } | undefined;

  const view = (): View => ({ ...box, yaw: (turn * Math.PI) / 180, spread, selected });

  function animate(from: number, to: number): void {
    cancelAnimationFrame(frame);
    if (reduced) {
      spread = to;
      return;
    }
    let start: number | undefined;
    const step = (now: number): void => {
      start ??= now;
      spread = spreadAt(from, to, now - start, SEPARATE_MS);
      if (spread !== to) frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
  }

  function toggle(): void {
    separated = !separated;
    animate(spread, separated ? 1 : 0);
  }

  function down(event: PointerEvent): void {
    drag = { x: event.clientX, turn, moved: false };
    canvas?.setPointerCapture(event.pointerId);
  }

  function move(event: PointerEvent): void {
    if (!drag) return;
    const delta = event.clientX - drag.x;
    if (Math.abs(delta) > 4) drag.moved = true;
    if (drag.moved) turn = Math.max(-70, Math.min(70, Math.round(drag.turn + delta / 5)));
  }

  function up(event: PointerEvent): void {
    if (drag && !drag.moved && canvas) {
      const rect = canvas.getBoundingClientRect();
      onselect?.(partAt(event.clientX - rect.left, event.clientY - rect.top, view()));
    }
    drag = undefined;
  }

  // Set up once, in the browser: it reads no state, so it never runs again.
  $effect(() => {
    const element = canvas!;
    const styles = getComputedStyle(element);
    const token = (name: string): string => styles.getPropertyValue(`--tv-metal-${name}`).trim();
    const colours = { graphite: token("graphite"), steel: token("steel"), copper: token("copper") };
    if (colours.graphite.startsWith("#")) palette = colours;

    const measure = (): void => {
      box = { width: element.clientWidth, height: element.clientHeight };
    };
    measure();
    const observer = typeof ResizeObserver === "undefined" ? undefined : new ResizeObserver(measure);
    observer?.observe(element);

    reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const from = initialSpread(reduced);
    spread = from;
    animate(from, 1);
    return () => {
      observer?.disconnect();
      cancelAnimationFrame(frame);
    };
  });

  $effect(() => {
    if (!canvas || !palette || box.width === 0) return;
    const context = canvas.getContext("2d");
    if (!context) return;
    const ratio = Math.min(2, window.devicePixelRatio || 1);
    canvas.width = Math.round(box.width * ratio);
    canvas.height = Math.round(box.height * ratio);
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    paint(context, project(view(), palette), box.width, box.height);
  });
</script>

<div class="tv-engine">
  <div
    class="tv-engine__figure"
    role="img"
    aria-label="Exploded engine in four parts, {names.join(', ')}. {names[selected]} part highlighted."
  >
    <canvas
      bind:this={canvas}
      class="tv-engine__canvas"
      onpointerdown={down}
      onpointermove={move}
      onpointerup={up}
      onpointercancel={() => (drag = undefined)}
    ></canvas>
  </div>
  <div class="tv-engine__controls">
    <label class="tv-engine__turn">
      <span>Turn</span>
      <input type="range" min="-70" max="70" step="5" bind:value={turn} />
    </label>
    <button type="button" class="tv-engine__toggle" onclick={toggle}>
      {separated ? "Assemble" : "Separate"}
    </button>
  </div>
</div>

<style>
  .tv-engine {
    display: flex;
    flex-direction: column;
    width: 100%;
    height: 100%;
  }

  .tv-engine__figure {
    position: relative;
    flex: 1;
    min-height: 0;
  }

  .tv-engine__canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    cursor: grab;
    /* a vertical swipe still scrolls the page */
    touch-action: pan-y;
  }

  .tv-engine__controls {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: var(--tv-space-4);
    color: var(--tv-text-muted);
    font-size: var(--tv-size-sm);
    /* clear of the request path, which runs along the lower edge */
    margin-bottom: var(--tv-space-3);
  }

  .tv-engine__turn {
    display: flex;
    align-items: center;
    gap: var(--tv-space-2);
    min-height: 44px;
  }

  .tv-engine__turn input {
    width: 128px;
    accent-color: var(--tv-action-primary);
  }

  .tv-engine__toggle {
    min-height: 44px;
    min-width: 96px;
    padding: 0 var(--tv-space-4);
    background: transparent;
    border: 1px solid var(--tv-border-glass);
    border-radius: var(--tv-radius-control);
    color: var(--tv-text-primary);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-sm);
    cursor: pointer;
  }

  .tv-engine__toggle:hover {
    background: var(--tv-surface-glass);
  }
</style>
