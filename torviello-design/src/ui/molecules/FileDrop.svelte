<!-- Copyright (c) 2026 Torviello. -->
<!-- One file, picked through a real file input; dropping it on the zone is an
     addition. A file outside `accept` is not passed on and the part says so; of
     several dropped files only the first is used, and it says that too, unless
     it takes several. -->
<script lang="ts">
  import { accepts } from "../../lib/accepts";

  interface Props {
    label: string;
    /** What may be added, in plain words. */
    hint: string;
    /** As on a file input, for example ".onnx" or "image/png,image/jpeg". */
    accept: string;
    disabled?: boolean;
    onfile?: (file: File) => void;
    /** Takes several files at once, given to `onfiles`. */
    multiple?: boolean;
    onfiles?: (files: File[]) => void;
  }

  let { label, hint, accept, disabled = false, onfile, multiple = false, onfiles }: Props = $props();

  const uid = $props.id();
  let over = $state(false);
  // counts up, so that the same words twice are still news to a screen reader
  let said = $state({ text: "", refused: false, turn: 0 });

  function take(files: FileList | null | undefined): void {
    if (!files?.[0] || disabled) return;
    const given = multiple ? Array.from(files) : [files[0]];
    const good = given.filter((file) => accepts(accept, file));
    const notes = given.filter((file) => !good.includes(file)).map((file) => `${file.name} was not added. This file type is not accepted.`);
    if (!multiple && files.length > 1) {
      notes.push(good.length ? `Only the first file, ${given[0]!.name}, is used.` : "Only the first file is used.");
    }
    said = { text: notes.join(" "), refused: good.length < given.length, turn: said.turn + 1 };
    if (!good.length) return;
    if (multiple) onfiles?.(good);
    else onfile?.(good[0]!);
  }

  function onchange(event: Event & { currentTarget: HTMLInputElement }): void {
    take(event.currentTarget.files);
    // the same file can be picked again
    event.currentTarget.value = "";
  }

  // Also when disabled: an unhandled drop makes the browser open the file.
  function ondragover(event: DragEvent): void {
    if (!event.dataTransfer?.types.includes("Files")) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = disabled ? "none" : "copy";
    over = !disabled;
  }

  function ondragleave(event: DragEvent & { currentTarget: HTMLElement }): void {
    if (!event.currentTarget.contains(event.relatedTarget as Node | null)) over = false;
  }

  function ondrop(event: DragEvent): void {
    if (!event.dataTransfer?.types.includes("Files")) return;
    event.preventDefault();
    over = false;
    take(event.dataTransfer?.files);
  }
</script>

<div class="tv-drop">
  <label class="tv-drop__zone" data-over={over} data-disabled={disabled} ondragenter={ondragover} {ondragover} {ondragleave} {ondrop}>
    <input type="file" {accept} {disabled} {multiple} aria-labelledby="{uid}-label" aria-describedby="{uid}-hint" {onchange} />
    <svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true" focusable="false">
      <path d="M12 16V4M7 9l5-5 5 5M4 15v5h16v-5" />
    </svg>
    <span class="tv-semibold" id="{uid}-label">{label}</span>
    <span class="tv-type-meta" id="{uid}-hint">{hint}</span>
  </label>
  <p class="tv-drop__said tv-size-sm" data-refused={said.refused} role="status">
    {#key said.turn}{#if said.text}<span>{said.text}</span>{/if}{/key}
  </p>
</div>

<style>
  .tv-drop__zone {
    position: relative;
    display: grid;
    justify-items: center;
    gap: var(--tv-space-2);
    padding: var(--tv-space-8) var(--tv-space-4);
    border: 1px dashed var(--tv-text-muted);
    border-radius: var(--tv-radius-panel);
    background: var(--tv-surface-glass);
    text-align: center;
    overflow-wrap: anywhere;
    cursor: pointer;
  }

  .tv-drop__zone:hover {
    background: var(--tv-surface-raised);
  }

  .tv-drop__zone[data-over="true"] {
    border-style: solid;
    border-color: var(--tv-action-primary);
    background: var(--tv-surface-raised);
  }

  .tv-drop__zone[data-disabled="true"] {
    border-color: var(--tv-border-glass);
    background: transparent;
    color: var(--tv-text-muted);
    cursor: default;
  }

  .tv-drop__zone:has(input:focus-visible) {
    outline: 2px solid var(--tv-focus-ring);
    outline-offset: 2px;
  }

  /* out of sight, still focusable and read aloud */
  input {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
  }

  svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
  }

  .tv-drop__said {
    margin: var(--tv-space-2) 0 0;
    color: var(--tv-text-muted);
    overflow-wrap: anywhere;
  }

  .tv-drop__said[data-refused="true"] {
    color: var(--tv-accent-orange-light);
  }

  .tv-drop__said:not(:has(span)) {
    margin: 0;
  }
</style>
