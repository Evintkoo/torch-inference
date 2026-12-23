<!-- Copyright (c) 2026 Torviello. -->
<!-- A labelled choice from a short list. -->
<script lang="ts">
  interface Props {
    id: string;
    label: string;
    options: readonly string[];
    value: string;
  }

  let { id, label, options, value = $bindable() }: Props = $props();
</script>

<label class="tv-type-meta" for={id}>{label}</label>
<select {id} bind:value>
  {#each options as option (option)}<option>{option}</option>{/each}
</select>

<style>
  label {
    display: block;
  }

  select {
    width: 100%;
    min-height: 44px;
    margin: var(--tv-space-2) 0 var(--tv-space-4);
    padding: 0 var(--tv-space-3);
    border: 1px solid var(--tv-border-glass);
    border-radius: var(--tv-radius-control);
    background: var(--tv-surface-card);
    color: var(--tv-text-primary);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-ui);
  }
</style>
