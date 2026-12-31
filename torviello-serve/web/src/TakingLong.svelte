<!-- Copyright (c) 2026 Torviello. -->
<!-- Said when something that may rightly take long has not ended yet. -->
<script lang="ts">
  import Button from "@torviello/design/src/ui/atoms/Button.svelte";

  let { onstop }: { /** Stops waiting; absent where that would hide what runs on. */ onstop?: () => void } = $props();
</script>

<p class="tv-type-muted" role="status">This is taking longer than usual.</p>
{#if onstop}<Button label="Stop waiting" variant="quiet" size="compact" onclick={onstop} />{/if}

<style>
  p {
    margin: 0;
  }
</style>
