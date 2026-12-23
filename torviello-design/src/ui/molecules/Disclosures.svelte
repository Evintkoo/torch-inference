<!-- Copyright (c) 2026 Torviello. -->
<!-- Questions that open in place; the first starts open. -->
<script lang="ts">
  let { items }: { items: readonly { question: string; answer: string }[] } = $props();
</script>

{#each items as item, i (item.question)}
  <details class="tv-details" open={i === 0}>
    <summary>{item.question}</summary>
    <p class="tv-type-muted">{item.answer}</p>
  </details>
{/each}

<style>
  .tv-details {
    border-top: 1px solid var(--tv-border-glass);
    padding: var(--tv-space-4) 0;
  }

  summary {
    min-height: 44px;
    cursor: pointer;
    font-size: var(--tv-size-md);
  }

  p {
    margin: var(--tv-space-2) 0 0;
  }
</style>
