<!-- Copyright (c) 2026 Torviello. -->
<!-- A model's licence: its name, linked when the address is a web address. -->
<script lang="ts">
  import type { Model } from "./api";
  import { webAddress } from "./format";

  let { licence }: { licence: Model["licence"] } = $props();

  const href = $derived(licence && webAddress(licence.url));
</script>

{#if !licence}
  <span class="tv-type-muted">not known</span>
{:else if href}
  <a class="tv-text-link" {href} target="_blank" rel="noopener noreferrer">{licence.name}</a>
{:else}
  <span>{licence.name}</span>
{/if}
