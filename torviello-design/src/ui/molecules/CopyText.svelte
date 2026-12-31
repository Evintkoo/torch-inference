<!-- Copyright (c) 2026 Torviello. -->
<!-- One value to take away, such as an address, with a button that copies it. -->
<script lang="ts">
  import Button from "../atoms/Button.svelte";

  let { text, label }: { text: string; /** The button's words. */ label: string } = $props();

  let copied = $state({ text: "", words: "" });

  async function copy(): Promise<void> {
    try {
      await navigator.clipboard.writeText(text);
      copied = { text, words: "Copied" };
    } catch {
      copied = { text, words: "Select the text and copy it." };
    }
  }
</script>

<div class="tv-copy">
  <code class="tv-mono">{text}</code>
  <Button {label} variant="quiet" size="compact" onclick={copy} />
  <span class="tv-type-muted" role="status">{copied.text === text ? copied.words : ""}</span>
</div>

<style>
  .tv-copy {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--tv-space-3);
  }

  code {
    padding: var(--tv-space-2) var(--tv-space-3);
    border-radius: var(--tv-radius-control);
    background: var(--tv-surface-card);
    font-size: var(--tv-size-base);
    overflow-wrap: anywhere;
  }
</style>
