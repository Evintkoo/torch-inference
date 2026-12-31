<!-- Copyright (c) 2026 Torviello. -->
<!-- Opens the search, and shows this computer's shortcut for it. -->
<script lang="ts">
  import { shortcut } from "./search";

  let { onclick }: { onclick: () => void } = $props();
</script>

<button type="button" {onclick} aria-keyshortcuts="Meta+K Control+K">Search <kbd class="tv-mono">{shortcut(navigator.platform)}</kbd></button>

<style>
  button {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: var(--tv-space-2);
    min-height: 36px;
    padding: 0 var(--tv-space-3);
    border: 0;
    border-radius: var(--tv-radius-control);
    background: var(--tv-surface-raised);
    color: var(--tv-text-primary);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-sm);
    cursor: pointer;
  }

  button:hover {
    background: var(--tv-border-glass);
  }

  kbd {
    padding: 0 var(--tv-space-1);
    border: 1px solid var(--tv-border-glass);
    border-radius: calc(var(--tv-radius-control) / 2);
    color: var(--tv-text-muted);
    font-size: var(--tv-size-xs);
  }

  @media (max-width: 820px) {
    button {
      display: none;
    }
  }
</style>
