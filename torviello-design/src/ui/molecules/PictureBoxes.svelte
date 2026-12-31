<!-- Copyright (c) 2026 Torviello. -->
<!-- A picture shown pixel for pixel as stored, with labelled boxes over it. The
     boxes are given in the picture's own pixels. -->
<script lang="ts">
  interface Props {
    src: string;
    alt: string;
    boxes: readonly { x: number; y: number; width: number; height: number; label: string }[];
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

  function onload(event: Event & { currentTarget: HTMLImageElement }): void {
    const { naturalWidth: width, naturalHeight: height } = event.currentTarget;
    size = { src, width, height };
  }
</script>

<div class="tv-picture" data-fit={fit || undefined}>
  <div class="tv-picture__frame" data-known={known || undefined} data-marking={(marked !== null && !!boxes[marked]) || undefined}
    style:--tv-ratio={known ? size.width / size.height : undefined}>
    <img {src} {alt} {onload} />
    {#each shown as box, i (i)}
      <svelte:element this={onmark ? "button" : "div"} type={onmark ? "button" : undefined} role={onmark ? "button" : undefined}
        class="tv-picture__box" aria-label={onmark ? box.label : undefined} data-marked={marked === i || undefined} data-end={box.x + box.width / 2 > size.width / 2 || undefined}
        style:left={share(box.x, size.width)} style:top={share(box.y, size.height)}
        style:width={share(box.width, size.width)} style:height={share(box.height, size.height)} style:z-index={rank[i]}
        onpointerenter={() => onmark?.(i)} onpointerleave={() => onmark?.(null)} onfocus={() => onmark?.(i)} onblur={() => onmark?.(null)}>
        <span class="tv-picture__label tv-size-xs tv-semibold">{box.label}</span>
      </svelte:element>
    {/each}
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

  .tv-picture__label {
    position: absolute;
    top: 0;
    left: 0;
    padding: 0 var(--tv-space-1);
    background: var(--tv-surface-base);
    color: var(--tv-text-primary);
    line-height: var(--tv-leading-ui);
    white-space: nowrap;
  }

  /* in the right half a label grows leftwards, so the picture's edge cannot cut it */
  [data-end] .tv-picture__label {
    right: 0;
    left: auto;
  }

  [data-marking] .tv-picture__box:not([data-marked]) {
    opacity: 0.3;
  }

  .tv-picture__box[data-marked] {
    z-index: 100 !important;
    border: 3px solid var(--tv-action-primary);
    box-shadow: 0 0 0 1px var(--tv-surface-base), inset 0 0 0 1px var(--tv-surface-base),
      0 0 0 2000px color-mix(in srgb, var(--tv-surface-base) 55%, transparent);
  }

  [data-marked] .tv-picture__label {
    background: var(--tv-action-primary);
    color: var(--tv-action-label);
  }
</style>
