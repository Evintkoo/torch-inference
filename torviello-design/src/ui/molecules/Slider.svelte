<!-- Copyright (c) 2026 Torviello. -->
<!-- A labelled native range, its value in words beside it. -->
<script lang="ts">
  interface Props {
    label: string;
    value: number;
    min: number;
    max: number;
    /** The value in words. */
    valueText: string;
  }

  let { label, value = $bindable(), min, max, valueText }: Props = $props();

  const uid = $props.id();
</script>

<div class="tv-slider">
  <label class="tv-semibold" for={uid}>{label}</label>
  <span class="tv-mono" aria-hidden="true">{valueText}</span>
  <input id={uid} type="range" {min} {max} aria-valuetext={valueText} bind:value style:--tv-filled="{((value - min) / (max - min)) * 100}%" />
</div>

<style>
  .tv-slider {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--tv-space-2) var(--tv-space-3);
    align-items: baseline;
  }

  input {
    appearance: none;
    grid-column: 1 / -1;
    width: 100%;
    height: 24px;
    margin: 0;
    background: transparent;
    cursor: pointer;
  }

  input::-webkit-slider-runnable-track {
    height: var(--tv-space-1);
    border-radius: var(--tv-space-1);
    background: linear-gradient(to right, var(--tv-action-primary) var(--tv-filled), color-mix(in srgb, var(--tv-text-primary) 45%, transparent) var(--tv-filled));
  }

  input::-webkit-slider-thumb {
    appearance: none;
    width: 16px;
    height: 16px;
    margin-top: calc(var(--tv-space-1) * -1.5);
    border-radius: 50%;
    background: var(--tv-action-primary);
  }

  input::-moz-range-track {
    height: var(--tv-space-1);
    background: color-mix(in srgb, var(--tv-text-primary) 45%, transparent);
  }

  input::-moz-range-progress {
    height: var(--tv-space-1);
    background: var(--tv-action-primary);
  }

  input::-moz-range-thumb {
    width: 16px;
    height: 16px;
    border: 0;
    border-radius: 50%;
    background: var(--tv-action-primary);
  }

  @media (max-width: 820px) {
    input {
      height: 44px;
    }
  }
</style>
