<!-- Copyright (c) 2026 Torviello. -->
<!-- A quiet action that reads as text, with a full-size touch target. -->
<script lang="ts">
  import type { HTMLButtonAttributes } from "svelte/elements";

  let { children, tone = "accent", class: extra = "", ...rest }: HTMLButtonAttributes & { tone?: "accent" | "plain" } = $props();
</script>

<button type="button" {...rest} class="tv-text-button tv-text-button--{tone} {extra}">{@render children?.()}</button>

<style>
  .tv-text-button {
    min-height: 44px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--tv-action-primary);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-ui);
    cursor: pointer;
  }

  .tv-text-button--plain {
    padding: 0 var(--tv-space-3);
    color: var(--tv-text-primary);
    font-size: var(--tv-size-sm);
  }

  .tv-text-button--plain:hover {
    color: var(--tv-action-primary);
  }
</style>
