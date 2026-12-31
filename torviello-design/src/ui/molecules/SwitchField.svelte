<!-- Copyright (c) 2026 Torviello. -->
<!-- A setting that is on or off, with what it does and what is wrong with it.
     The state is said in words. -->
<script lang="ts">
  interface Props {
    label: string;
    checked: boolean;
    hint?: string;
    error?: string;
    onchange: (checked: boolean) => void;
  }

  let { label, checked, hint, error, onchange }: Props = $props();

  const uid = $props.id();
</script>

<div class="tv-switch">
  <span class="tv-type-meta" id="{uid}-label">{label}</span>
  <button type="button" role="switch" aria-checked={checked} aria-labelledby="{uid}-label"
    aria-describedby={[hint && `${uid}-hint`, error && `${uid}-error`].filter(Boolean).join(" ") || undefined}
    onclick={() => onchange(!checked)}>{checked ? "On" : "Off"}</button>
  {#if hint}<p class="tv-type-meta" id="{uid}-hint">{hint}</p>{/if}
  <p class="tv-switch__error tv-size-sm" id="{uid}-error" aria-live="polite">{#if error}<span aria-hidden="true">!</span> {error}{/if}</p>
</div>

<style>
  .tv-switch {
    display: grid;
    justify-items: start;
    gap: var(--tv-space-2);
    margin-bottom: var(--tv-space-6);
  }

  button {
    min-width: 72px;
    min-height: 44px;
    border: 1px solid var(--tv-text-muted);
    border-radius: var(--tv-radius-control);
    background: var(--tv-surface-glass);
    color: var(--tv-text-primary);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-ui);
    cursor: pointer;
  }

  /* on is said by the word; the line under it shows it at a glance */
  button[aria-checked="true"] {
    box-shadow: inset 0 -3px var(--tv-action-primary);
  }

  p {
    margin: 0;
  }

  .tv-switch__error {
    color: var(--tv-accent-orange-light);
  }

  .tv-switch__error:empty {
    display: none;
  }
</style>
