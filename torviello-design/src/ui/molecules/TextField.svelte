<!-- Copyright (c) 2026 Torviello. -->
<!-- A labelled text, multiline or number input with its hint and error. A
     number field binds a number, or null when it is empty. -->
<script lang="ts">
  import type { HTMLInputAttributes } from "svelte/elements";

  interface Props {
    label: string;
    value: string | number | null;
    hint?: string;
    /** What is wrong and how to fix it; marks the field invalid. */
    error?: string;
    type?: "text" | "number" | "multiline";
    /** Number fields only. */
    min?: number;
    max?: number;
    disabled?: boolean;
  }

  let { label, value = $bindable(), hint, error, type = "text", min, max, disabled = false }: Props = $props();

  const uid = $props.id();
  const shared: HTMLInputAttributes = $derived({
    id: uid,
    disabled,
    "aria-invalid": error ? "true" : undefined,
    "aria-describedby": [hint && `${uid}-hint`, error && `${uid}-error`].filter(Boolean).join(" ") || undefined,
  });
</script>

<div class="tv-field">
  <label class="tv-type-meta" for={uid}>{label}</label>
  <!-- an element each, because a two-way binding needs a fixed type -->
  {#if type === "number"}
    <input {...shared} type="number" {min} {max} bind:value />
  {:else if type === "multiline"}
    <textarea id={uid} {disabled} aria-invalid={error ? "true" : undefined} aria-describedby={shared["aria-describedby"]} rows="6" bind:value></textarea>
  {:else}
    <input {...shared} type="text" bind:value />
  {/if}
  {#if hint}<p class="tv-type-meta" id="{uid}-hint">{hint}</p>{/if}
  <p class="tv-field__error tv-size-sm" id="{uid}-error" aria-live="polite">
    {#if error}<span aria-hidden="true">!</span> {error}{/if}
  </p>
</div>

<style>
  .tv-field {
    margin-bottom: var(--tv-space-6);
  }

  label {
    display: block;
    margin-bottom: var(--tv-space-2);
  }

  input,
  textarea {
    box-sizing: border-box;
    width: 100%;
    min-height: 52px;
    padding: 0 var(--tv-space-4);
    border: 1px solid var(--tv-text-muted);
    border-radius: var(--tv-radius-control);
    background: var(--tv-surface-glass);
    color: var(--tv-text-primary);
    color-scheme: dark;
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-ui);
  }

  textarea {
    padding-block: var(--tv-space-3);
    line-height: var(--tv-leading-ui);
    resize: vertical;
  }

  input:hover:not(:disabled),
  textarea:hover:not(:disabled) {
    background: var(--tv-surface-raised);
  }

  input:focus-visible,
  textarea:focus-visible {
    outline-offset: -1px;
  }

  input[aria-invalid="true"],
  textarea[aria-invalid="true"] {
    border: 2px solid var(--tv-accent-orange-light);
  }

  input:disabled,
  textarea:disabled {
    border-style: dashed;
    border-color: var(--tv-border-glass);
    background: transparent;
    color: var(--tv-text-muted);
  }

  p {
    margin: var(--tv-space-2) 0 0;
  }

  .tv-field__error {
    color: var(--tv-accent-orange-light);
  }

  .tv-field__error:empty {
    margin: 0;
  }
</style>
