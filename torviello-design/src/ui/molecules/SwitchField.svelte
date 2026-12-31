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
    onclick={() => onchange(!checked)}>
    <span class="tv-switch__track" aria-hidden="true"><span class="tv-switch__knob"></span></span>
    {checked ? "On" : "Off"}
  </button>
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
    display: inline-flex;
    align-items: center;
    gap: var(--tv-space-3);
    min-width: 72px;
    min-height: 44px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--tv-text-primary);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-ui);
    cursor: pointer;
  }

  /* the knob's side and the word say it; the colour only helps */
  .tv-switch__track {
    display: flex;
    box-sizing: border-box;
    width: 44px;
    height: 24px;
    padding: 3px;
    border: 1px solid var(--tv-text-muted);
    border-radius: 12px;
  }

  .tv-switch__knob {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--tv-text-muted);
  }

  button[aria-checked="true"] .tv-switch__track {
    justify-content: flex-end;
    border-color: var(--tv-action-primary);
    background: var(--tv-action-primary);
  }

  button[aria-checked="true"] .tv-switch__knob {
    background: var(--tv-action-label);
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
