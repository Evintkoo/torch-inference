<!-- Copyright (c) 2026 Torviello. -->
<!-- The middle of the Playground: the photo on view with what was found in it,
     or the place to put one. -->
<script lang="ts">
  import Button from "@torviello/design/src/ui/atoms/Button.svelte";
  import FileDrop from "@torviello/design/src/ui/molecules/FileDrop.svelte";
  import PictureBoxes from "@torviello/design/src/ui/molecules/PictureBoxes.svelte";

  interface Props {
    photo: { file: File; url: string; note: string } | null;
    boxes: readonly { x: number; y: number; width: number; height: number; label: string }[];
    marked: number | null;
    onmark: (box: number | null) => void;
    /** The answer has taken long enough to say that it is being read. */
    slow: boolean;
    /** That only the first of several dropped files is used, or "". */
    several: string;
    /** A file is being dragged over the photo. */
    dragging: boolean;
    /** Why the chosen file is not a photo that can be used, or "". */
    refusal: string;
    /** The address of the sample photo, or "". */
    sample: string;
    accept: string;
    disabled: boolean;
    onfile: (file: File) => void;
    onsample: () => void;
  }

  let { photo, boxes, marked, onmark, slow, several, dragging, refusal, sample, accept, disabled, onfile, onsample }: Props = $props();
</script>

{#if photo}
  <div class="stage">
    <div class="stage__picture">
      <PictureBoxes src={photo.url} alt={photo.file.name} {boxes} fit {marked} {onmark} />
      {#if slow}<p class="stage__wait" role="status">Reading the photo…</p>{/if}
    </div>
    {#if photo.note || several}<p class="tv-type-muted">{photo.note} {several}</p>{/if}
    {#if dragging}<div class="stage__drop tv-semibold">Drop to run it</div>{/if}
  </div>
{:else}
  <div class="stage">
    <div class="stage__empty">
      <FileDrop label="Add a photo" hint="JPEG or PNG. Drop it here, choose it, or paste it." {accept} {disabled} {onfile} />
    </div>
    <p class="why" role="alert">{refusal}</p>
    {#if sample}<Button label="Try a sample photo" variant="quiet" size="compact" {disabled} onclick={onsample} />{/if}
  </div>
{/if}

<style>
  .stage {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--tv-space-2);
    box-sizing: border-box;
    height: 100%;
    padding: var(--tv-space-4);
  }

  .stage p {
    margin: 0;
  }

  .stage p:empty {
    display: none;
  }

  .why {
    min-width: 0;
    color: var(--tv-accent-orange-light);
    overflow-wrap: anywhere;
  }

  .stage__picture {
    position: relative;
    flex: 1;
    align-self: stretch;
    min-height: 0;
  }

  .stage__picture .stage__wait {
    position: absolute;
    bottom: var(--tv-space-3);
    left: var(--tv-space-3);
    padding: var(--tv-space-1) var(--tv-space-3);
    border-radius: var(--tv-radius-control);
    background: var(--tv-surface-elevated);
  }

  .stage__empty {
    display: grid;
    flex: 1;
    align-self: stretch;
    min-height: 220px;
  }

  /* the drop area is the whole middle */
  .stage__empty :global(.tv-drop) {
    display: grid;
    grid-template-rows: minmax(0, 1fr) auto;
  }

  .stage__empty :global(.tv-drop__zone) {
    align-content: center;
  }

  .stage__drop {
    position: absolute;
    inset: var(--tv-space-3);
    display: grid;
    place-items: center;
    border: 2px dashed var(--tv-action-primary);
    border-radius: var(--tv-radius-panel);
    background: color-mix(in srgb, var(--tv-surface-base) 88%, transparent);
    pointer-events: none;
    font-size: var(--tv-size-md);
  }

  @media (max-width: 820px) {
    .stage {
      height: auto;
      padding: var(--tv-space-3);
    }

    /* the photo takes the width; its height follows its shape */
    .stage__picture {
      flex: none;
      height: min(70dvh, 100vw);
    }
  }
</style>
