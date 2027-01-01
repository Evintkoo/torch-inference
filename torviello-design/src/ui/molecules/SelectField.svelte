<!-- Copyright (c) 2026 Torviello. -->
<!-- A labelled choice from a short list. -->
<script lang="ts">
  interface Props {
    id: string;
    label: string;
    /** A plain string is both what is shown and what is chosen. */
    options: readonly (string | { value: string; label: string })[];
    value: string;
    disabled?: boolean;
    /** Small, for a tool's bar; the label is then for screen readers only. */
    compact?: boolean;
    /** Shows the label of a compact field. */
    labelled?: boolean;
    /** Told only when the person chooses. */
    onchange?: (value: string) => void;
  }

  let { id, label, options, value = $bindable(), disabled = false, compact = false, labelled = false, onchange }: Props = $props();

  const choices = $derived(options.map((o) => (typeof o === "string" ? { value: o, label: o } : o)));
</script>

<label class="tv-type-meta" class:hidden={compact && !labelled} for={id}>{label}</label>
<div class="tv-select" class:compact>
  <select {id} bind:value {disabled} onchange={(event) => onchange?.(event.currentTarget.value)}>
    {#each choices as choice (choice.value)}<option value={choice.value}>{choice.label}</option>{/each}
  </select>
  <svg viewBox="0 0 12 8" width="12" height="8" aria-hidden="true"><path d="M1 1.5 6 6.5 11 1.5" /></svg>
</div>

<style>
  label {
    display: block;
  }

  .tv-select {
    position: relative;
    margin: var(--tv-space-2) 0 var(--tv-space-6);
  }

  .hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  .compact {
    min-width: 0;
    max-width: 16rem;
    margin: 0;
  }

  select {
    appearance: none;
    width: 100%;
    min-height: 52px;
    padding: 0 var(--tv-space-12) 0 var(--tv-space-4);
    border: 1px solid var(--tv-border-glass);
    border-radius: var(--tv-radius-control);
    background: var(--tv-surface-glass);
    color: var(--tv-text-primary);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-ui);
    cursor: pointer;
  }

  .compact select {
    min-height: 40px;
    padding: 0 var(--tv-space-8) 0 var(--tv-space-3);
    border-color: var(--tv-text-muted);
    font-size: var(--tv-size-sm);
    text-overflow: ellipsis;
  }

  .compact svg {
    right: var(--tv-space-3);
  }

  /* a phone zooms into a field with smaller text */
  @media (max-width: 820px) {
    .compact select {
      min-height: 44px;
      font-size: var(--tv-size-base);
    }
  }

  select:disabled {
    border-style: dashed;
    color: var(--tv-text-muted);
    cursor: default;
  }

  select:hover:not(:disabled) {
    background: var(--tv-surface-raised);
  }

  /* one ring on the border itself, not a second frame around it */
  select:focus-visible {
    outline-offset: -1px;
  }

  option {
    background: var(--tv-surface-card);
    color: var(--tv-text-primary);
  }

  svg {
    position: absolute;
    top: calc(50% - 4px);
    right: var(--tv-space-4);
    fill: none;
    stroke: var(--tv-text-muted);
    stroke-width: 1.5;
    pointer-events: none;
  }

  /* Browsers that can style the open list draw it in the theme; the others
     keep the system list. */
  @supports (appearance: base-select) {
    select,
    select::picker(select) {
      appearance: base-select;
    }

    select {
      align-items: center;
    }

    select::picker-icon {
      display: none;
    }

    select::picker(select) {
      margin-top: var(--tv-space-1);
      padding: var(--tv-space-1);
      border: 1px solid var(--tv-border-glass);
      border-radius: var(--tv-radius-control);
      background: var(--tv-surface-card);
    }

    option {
      min-height: 44px;
      padding: 0 var(--tv-space-3);
      border-radius: calc(var(--tv-radius-control) / 2);
    }

    option:hover,
    option:focus-visible {
      background: var(--tv-surface-raised);
      outline: none;
    }

    option:checked {
      color: var(--tv-action-primary);
    }

    option::checkmark {
      display: none;
    }
  }
</style>
