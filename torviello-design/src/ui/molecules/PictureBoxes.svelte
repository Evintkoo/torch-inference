<!-- Copyright (c) 2026 Torviello. -->
<!-- A picture shown pixel for pixel as stored, with labelled boxes over it. The
     boxes are given in the picture's own pixels. -->
<script lang="ts">
  import { anyPlace, overlaps, placeLabels, shorten, type Rect } from "../../lib/labels";

  interface Props {
    src: string;
    alt: string;
    /** `tail` is the end of a label that is kept when the name has to be shortened. */
    boxes: readonly { x: number; y: number; width: number; height: number; label: string; tail?: string }[];
    /** As large as the surrounding area allows, instead of its own size. */
    fit?: boolean;
    /** The box marked elsewhere, by its place; the others step back. */
    marked?: number | null;
    /** With this, boxes can be pointed at and focused, and say which. */
    onmark?: (box: number | null) => void;
  }

  let { src, alt, boxes, fit = false, marked = null, onmark }: Props = $props();

  // the size belongs to one picture, so it is kept with that picture's address
  let size = $state({ src: "", width: 0, height: 0 });
  const known = $derived(size.src === src && size.width > 0);
  const shown = $derived(known ? boxes : []);
  const share = (part: number, whole: number) => `${(part / whole) * 100}%`;
  // the smaller the box, the higher it lies, so none hides inside another
  const rank = $derived(boxes.map((box) => 1 + boxes.filter((other) => other.width * other.height > box.width * box.height).length));

  // the frame's size follows the window; the labels' type is read once
  let frameWidth = $state(0);
  let frameHeight = $state(0);
  let probe = $state<HTMLElement>();
  let probeHeight = $state(0);
  let type = $state.raw<{ font: string; height: number; padding: number } | null>(null);
  /** The box pointed at here, where nobody else is told. */
  let over = $state<number | null>(null);
  const on = $derived(marked ?? over);

  function readType(): void {
    // nothing has a size while the picture is not on view
    if (!probe?.offsetHeight) return;
    const style = getComputedStyle(probe);
    type = {
      font: `${style.fontWeight} ${style.fontSize} ${style.fontFamily}`,
      height: probe.offsetHeight,
      padding: parseFloat(style.paddingLeft) + parseFloat(style.paddingRight),
    };
  }

  // read again each time the probe gets a size: the photo may arrive unseen
  $effect(() => {
    if (!probeHeight) return;
    readType();
    // a font that arrives later is wider or narrower than the one it replaces
    void document.fonts?.ready.then(readType);
  });

  const pen = typeof document === "undefined" ? null : document.createElement("canvas").getContext("2d");
  const measured = new Map<string, number>();
  function widthOf(words: string, font: string, padding: number): number {
    const key = `${font}|${words}`;
    let width = measured.get(key);
    if (width === undefined) {
      if (pen) pen.font = font;
      // two to spare, so that the words never run past the room kept for them
      width = Math.ceil(pen ? pen.measureText(words).width : words.length * 8) + padding + 2;
      measured.set(key, width);
    }
    return width;
  }

  /** The labels' places in the frame's pixels, worked out without reading the
      page, so that moving a threshold costs no layout. */
  const layout = $derived.by(() => {
    if (!known || !type || !frameWidth || !frameHeight) return null;
    const scale = { x: frameWidth / size.width, y: frameHeight / size.height };
    const drawn: Rect[] = shown.map((b) => ({ x: b.x * scale.x, y: b.y * scale.y, width: b.width * scale.x, height: b.height * scale.y }));
    const measure = (words: string) => widthOf(words, type!.font, type!.padding);
    const words = shown.map((b) => shorten(b.label, b.tail ?? "", (w) => measure(w) <= frameWidth));
    const widths = words.map(measure);
    const picture = { width: frameWidth, height: frameHeight };
    return { drawn, words, widths, picture, places: placeLabels(drawn, widths, type.height, picture) };
  });

  /** The label of the box asked for, always whole; what it lies over gives way. */
  const raised = $derived(
    layout && on !== null && layout.drawn[on]
      ? (layout.places[on] ?? anyPlace(layout.drawn[on]!, layout.widths[on]!, type!.height, layout.picture))
      : null,
  );
  const labels = $derived(
    shown.map((box, i) => {
      if (!layout) return { at: null, hidden: false };
      const at = i === on ? raised : layout.places[i]!;
      return { at, hidden: !at || (i !== on && !!raised && overlaps(at, raised)) };
    }),
  );

  function point(box: number | null): void {
    over = box;
    onmark?.(box);
  }

  /** A finger leaves after every tap, also one on the box that holds the focus
      and so is not focused anew: the mark stays with the focus. */
  function leave(event: PointerEvent & { currentTarget: Element }): void {
    if (event.pointerType === "mouse") return point(null);
    const boxes = event.currentTarget.closest(".tv-picture__frame")?.querySelectorAll(".tv-picture__box");
    const held = [...(boxes ?? [])].indexOf(document.activeElement!);
    point(held < 0 ? null : held);
  }

  /** A label lies outside its box's button, so a press on it is handed on. */
  function press(event: MouseEvent & { currentTarget: Element }, box: number): void {
    if (!onmark) return;
    // or the press would take the focus away again
    event.preventDefault();
    event.currentTarget.closest(".tv-picture__frame")?.querySelectorAll<HTMLElement>(".tv-picture__box")[box]?.focus();
  }

  function onload(event: Event & { currentTarget: HTMLImageElement }): void {
    const { naturalWidth: width, naturalHeight: height } = event.currentTarget;
    size = { src, width, height };
  }
</script>

<div class="tv-picture" data-fit={fit || undefined}>
  <div class="tv-picture__frame" data-known={known || undefined} data-marking={(marked !== null && !!boxes[marked]) || undefined}
    style:--tv-ratio={known ? size.width / size.height : undefined} bind:clientWidth={frameWidth} bind:clientHeight={frameHeight}>
    <img {src} {alt} {onload} />
    <!-- two layers, so that every label is over every box, however many -->
    <div class="tv-picture__boxes">
      {#each shown as box, i (i)}
        <svelte:element this={onmark ? "button" : "div"} type={onmark ? "button" : undefined} role={onmark ? "button" : undefined}
          class="tv-picture__box" aria-label={onmark ? box.label : undefined} data-marked={marked === i || undefined}
          style:left={share(box.x, size.width)} style:top={share(box.y, size.height)}
          style:width={share(box.width, size.width)} style:height={share(box.height, size.height)} style:z-index={rank[i]}
          onpointerenter={() => point(i)} onpointerleave={leave} onfocus={() => point(i)} onblur={() => point(null)}></svelte:element>
      {/each}
      {#if marked !== null && shown[marked]}
        {@const box = shown[marked]!}
        <div class="tv-picture__outline" style:left={share(box.x, size.width)} style:top={share(box.y, size.height)}
          style:width={share(box.width, size.width)} style:height={share(box.height, size.height)}></div>
      {/if}
    </div>
    <div class="tv-picture__labels">
      {#each shown as box, i (i)}
        {@const { at, hidden } = labels[i]!}
        {@const end = box.x + box.width / 2 > size.width / 2}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <span class="tv-picture__label tv-size-xs tv-semibold" data-box={i} data-marked={marked === i || undefined} {hidden} aria-hidden={onmark ? "true" : undefined}
          style:left={at ? `${at.x}px` : share(box.x + (end ? box.width : 0), size.width)}
          style:top={at ? `${at.y}px` : share(box.y, size.height)} style:width={at ? `${at.width}px` : undefined}
          style:translate={!at && end ? "-100%" : undefined}
          onpointerenter={() => point(i)} onpointerleave={leave} onmousedown={(event) => press(event, i)}>{layout?.words[i] ?? box.label}</span>
      {/each}
    </div>
    <span class="tv-picture__probe tv-size-xs tv-semibold" bind:this={probe} bind:offsetHeight={probeHeight} aria-hidden="true">Ag</span>
  </div>
</div>

<style>
  .tv-picture {
    text-align: center;
  }

  /* wraps the picture exactly, so shares of the frame are shares of the picture */
  .tv-picture__frame {
    position: relative;
    display: inline-block;
    max-width: 100%;
    overflow: hidden;
    border-radius: var(--tv-radius-control);
    line-height: 0;
    vertical-align: top;
    isolation: isolate;
  }

  img {
    display: block;
    max-width: 100%;
    max-height: 70vh;
    /* the engine reads the stored pixels, so no turning on the way to the screen */
    image-orientation: none;
  }

  .tv-picture[data-fit] {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    container-type: size;
  }

  [data-fit] img {
    max-height: 100cqh;
  }

  /* the largest frame of the picture's own proportions that the area holds */
  [data-fit] [data-known] {
    width: min(100cqw, calc(100cqh * var(--tv-ratio)));
    aspect-ratio: var(--tv-ratio);
  }

  [data-fit] [data-known] img {
    width: 100%;
    height: 100%;
    max-height: none;
  }

  /* each layer keeps its own stacking to itself; the photo is pointed at
     through the empty parts */
  .tv-picture__boxes,
  .tv-picture__labels {
    position: absolute;
    inset: 0;
    isolation: isolate;
    pointer-events: none;
  }

  .tv-picture__boxes {
    z-index: 1;
  }

  .tv-picture__labels {
    z-index: 2;
  }

  .tv-picture__box,
  .tv-picture__label {
    pointer-events: auto;
  }

  /* a light line with a dark line on both sides shows on any photo */
  .tv-picture__box {
    position: absolute;
    box-sizing: border-box;
    margin: 0;
    padding: 0;
    border: 2px solid var(--tv-text-primary);
    border-radius: calc(var(--tv-radius-control) / 4);
    background: none;
    box-shadow: 0 0 0 1px var(--tv-surface-base), inset 0 0 0 1px var(--tv-surface-base);
    color: var(--tv-text-primary);
    font-family: var(--tv-font-sans);
    text-align: left;
  }

  .tv-picture__label,
  .tv-picture__probe {
    position: absolute;
    box-sizing: border-box;
    padding: 0 var(--tv-space-1);
    line-height: var(--tv-leading-ui);
    white-space: nowrap;
  }

  .tv-picture__label {
    background: var(--tv-surface-base);
    color: var(--tv-text-primary);
    font-family: var(--tv-font-sans);
    text-align: left;
  }

  .tv-picture__probe {
    top: 0;
    left: 0;
    visibility: hidden;
    font-family: var(--tv-font-sans);
  }

  [data-marking] .tv-picture__box:not([data-marked]) {
    opacity: 0.3;
  }

  /* The marked box's line is drawn over the other boxes, whatever their number,
     and takes no pointer: the box keeps its place, so a smaller one inside it
     can still be pointed at. The labels' layer is above. */
  .tv-picture__box[data-marked] {
    border-color: transparent;
    box-shadow: none;
  }

  .tv-picture__outline {
    position: absolute;
    z-index: 2147483647;
    box-sizing: border-box;
    border: 3px solid var(--tv-action-primary);
    border-radius: calc(var(--tv-radius-control) / 4);
    box-shadow: 0 0 0 1px var(--tv-surface-base), inset 0 0 0 1px var(--tv-surface-base),
      0 0 0 2000px color-mix(in srgb, var(--tv-surface-base) 55%, transparent);
  }

  [data-marking] .tv-picture__label:not([data-marked]) {
    opacity: 0.3;
  }

  .tv-picture__label[data-marked] {
    z-index: 1;
    background: var(--tv-action-primary);
    color: var(--tv-action-label);
  }
</style>
