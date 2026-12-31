<!-- Copyright (c) 2026 Torviello. -->
<!-- One model offered for download, with what it costs and under which licence. -->
<script lang="ts">
  import Button from "@torviello/design/src/ui/atoms/Button.svelte";
  import StatusPill from "@torviello/design/src/ui/molecules/StatusPill.svelte";

  import type { Model } from "./api";
  import type { Controls } from "./controls";
  import Downloading from "./Downloading.svelte";
  import { bytes } from "./format";
  import Licence from "./Licence.svelte";

  let { title, model, controls }: { title: string; model: Model; controls: Controls } = $props();

  const off = $derived(!controls.up || !!controls.pending[model.id]);
  const refused = $derived(controls.errors[model.id] ?? "");
  // the page's status region says this one aloud
  const failed = $derived(!refused && model.state === "failed" && model.error ? `${model.error} Download it again.` : "");
</script>

<section class="offer" aria-label={title} tabindex="-1" data-region>
  <h3 class="tv-semibold">{title}</h3>
  <p class="name tv-semibold">{model.name}</p>
  <p class="tv-type-muted">{model.description}</p>
  <dl>
    <div><dt class="tv-type-muted">Download</dt><dd class="tv-mono">{bytes(model.size_bytes)}</dd></div>
    <div><dt class="tv-type-muted">Memory when loaded</dt><dd class="tv-mono">{bytes(model.memory_bytes)}</dd></div>
    <div><dt class="tv-type-muted">Licence</dt><dd><Licence licence={model.licence} /></dd></div>
  </dl>
  {#if model.licence?.note}<p class="tv-type-muted">{model.licence.note}</p>{/if}
  <p class="why" role="alert">{refused}</p>
  {#if failed}<p class="why" data-next>{failed}</p>{/if}
  <div class="act">
    {#if model.state === "absent"}
      <Button label="Download" size="compact" disabled={off} onclick={() => controls.run(model.id, "download")} />
    {:else if model.state === "failed"}
      <Button label="Download again" size="compact" disabled={off} onclick={() => controls.run(model.id, "download")} />
    {:else if model.state === "downloading"}
      <div class="progress"><Downloading {model} /></div>
      <Button label="Cancel" variant="quiet" size="compact" disabled={off} onclick={() => controls.run(model.id, "cancelDownload")} />
    {:else}
      <span data-next><StatusPill state="busy" label={model.state === "loading" ? "Loading" : "Downloaded"} bare /></span>
    {/if}
  </div>
</section>

<style>
  .offer {
    display: grid;
    gap: var(--tv-space-2);
    overflow-wrap: anywhere;
  }

  h3,
  p {
    margin: 0;
    font-size: var(--tv-size-sm);
  }

  .name {
    font-size: var(--tv-size-base);
  }

  dl {
    display: grid;
    gap: var(--tv-space-1);
    margin: 0;
  }

  dl div {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--tv-space-3);
  }

  dd {
    margin: 0;
    text-align: right;
  }

  .why {
    color: var(--tv-accent-orange-light);
  }

  .why:empty {
    display: none;
  }

  .act {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--tv-space-3);
  }

  .progress {
    flex: 1 1 100%;
  }
</style>
