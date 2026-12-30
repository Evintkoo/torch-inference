<!-- Copyright (c) 2026 Torviello. -->
<!-- A picture shown pixel for pixel as stored, with labelled boxes over it. The
     boxes are given in the picture's own pixels. -->
<script lang="ts">
  interface Props {
    src: string;
    alt: string;
    boxes: readonly { x: number; y: number; width: number; height: number; label: string }[];
  }

  let { src, alt, boxes }: Props = $props();

  // the size belongs to one picture, so it is kept with that picture's address
  let size = $state({ src: "", width: 0, height: 0 });
  const shown = $derived(size.src === src && size.width > 0 ? boxes : []);
  const share = (part: number, whole: number) => `${(part / whole) * 100}%`;

  function onload(event: Event & { currentTarget: HTMLImageElement }): void {
    const { naturalWidth: width, naturalHeight: height } = event.currentTarget;
    size = { src, width, height };
  }
</script>

<div class="tv-picture">
  <div class="tv-picture__frame">
    <img {src} {alt} {onload} />
    {#each shown as box, i (i)}
      <div
        class="tv-picture__box"
        style:left={share(box.x, size.width)}
        style:top={share(box.y, size.height)}
        style:width={share(box.width, size.width)}
        style:height={share(box.height, size.height)}
      >
        <span class="tv-picture__label tv-size-xs tv-semibold">{box.label}</span>
      </div>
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
  }

  img {
    display: block;
    max-width: 100%;
    max-height: 70vh;
    /* the engine reads the stored pixels, so no turning on the way to the screen */
    image-orientation: none;
  }

  .tv-picture__box {
    position: absolute;
    box-sizing: border-box;
    border: 2px solid var(--tv-action-primary);
    text-align: left;
  }

  .tv-picture__label {
    position: absolute;
    top: 0;
    left: 0;
    padding: 0 var(--tv-space-1);
    background: var(--tv-action-primary);
    color: var(--tv-action-label);
    line-height: var(--tv-leading-ui);
    white-space: nowrap;
  }
</style>
