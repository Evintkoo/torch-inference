<!-- Copyright (c) 2026 Torviello. -->
<!-- One model offered for download, with what it costs and under which licence. -->
<script lang="ts">
  import Button from "@torviello/design/src/ui/atoms/Button.svelte";
  import TextButton from "@torviello/design/src/ui/atoms/TextButton.svelte";
  import StatusPill from "@torviello/design/src/ui/molecules/StatusPill.svelte";

  import type { Model } from "./api";
  import type { Controls } from "./controls";
  import Downloading from "./Downloading.svelte";
  import { bytes } from "./format";
  import Licence from "./Licence.svelte";

  let { title, model, controls }: { title: string; model: Model; controls: Controls } = $props();

  const off = $derived(!controls.up || !!controls.pending[model.id]);
  const why = $derived(controls.errors[model.id] || (model.state === "failed" ? model.error : ""));
</script>

<section class="offer tv-panel" aria-label={title}>
  <h2 class="tv-type-title-sm">{title}</h2>
  <p class="offer__name tv-semibold">{model.name}</p>
  <p class="tv-type-muted">{model.description}</p>
  <dl class="offer__facts tv-size-sm">
    <div><dt>Download</dt><dd class="tv-mono">{bytes(model.size_bytes)}</dd></div>
    <div><dt>Memory when loaded</dt><dd class="tv-mono">{bytes(model.memory_bytes)}</dd></div>
    <div><dt>Licence</dt><dd><Licence licence={model.licence} /></dd></div>
  </dl>
  {#if model.licence?.note}<p class="tv-type-meta">{model.licence.note}</p>{/if}
  <p class="offer__why tv-size-sm" role="alert">{why}</p>
  <div class="offer__act">
    {#if model.state === "absent"}
      <Button label="Download" disabled={off} onclick={() => controls.run(model.id, "download")} />
    {:else if model.state === "failed"}
      <Button label="Download again" disabled={off} onclick={() => controls.run(model.id, "download")} />
    {:else if model.state === "downloading"}
      <div class="offer__progress"><Downloading {model} /></div>
      <TextButton disabled={off} onclick={() => controls.run(model.id, "cancelDownload")}>Cancel</TextButton>
    {:else}
      <StatusPill state="busy" label={model.state === "loading" ? "Loading" : "Downloaded"} />
    {/if}
  </div>
</section>

<style>
  .offer {
    overflow-wrap: anywhere;
  }

  h2,
  p {
    margin: 0 0 var(--tv-space-3);
  }

  .offer__facts {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tv-space-3) var(--tv-space-8);
    margin: var(--tv-space-4) 0;
  }

  dt {
    color: var(--tv-text-muted);
  }

  dd {
    margin: 0;
  }

  .offer__facts :global(a) {
    min-height: 0;
  }

  .offer__why {
    color: var(--tv-accent-orange-light);
  }

  .offer__why:empty {
    margin: 0;
  }

  .offer__act {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--tv-space-4);
  }

  .offer__progress {
    flex: 1 1 16rem;
  }
</style>
