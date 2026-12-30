<!-- Copyright (c) 2026 Torviello. -->
<!-- How far a model's download is: percent, amount and a rough time left. -->
<script lang="ts">
  import Progress from "@torviello/design/src/ui/molecules/Progress.svelte";

  import type { Model } from "./api";
  import { timeLeft } from "./download";
  import { bytes } from "./format";

  let { model, short = false }: { model: Model; short?: boolean } = $props();

  const done = $derived(model.downloaded_bytes ?? 0);
  const percent = $derived(model.size_bytes ? Math.floor((done / model.size_bytes) * 100) : null);
  const left = $derived(timeLeft(model.id, done, model.size_bytes));
  // said aloud in quarters, not every second
  const step = $derived(percent === null ? 0 : Math.floor(percent / 25) * 25);
</script>

<div class="downloading">
  <Progress label="Downloading {model.name}" value={done} max={model.size_bytes} />
  <span class="tv-type-muted tv-mono">
    {#if model.downloaded_bytes === null}Starting
    {:else}{percent === null ? "" : `${percent}% · `}{bytes(done)}{model.size_bytes === null ? "" : ` of ${bytes(model.size_bytes)}`}{short ? "" : ` · ${left}`}{/if}
  </span>
  {#if !short}<span class="sr" role="status">Downloading {model.name}: {step}%</span>{/if}
</div>

<style>
  .downloading {
    display: grid;
    gap: var(--tv-space-1);
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
