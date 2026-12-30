<!-- Copyright (c) 2026 Torviello. -->
<!-- The selected model: what can be done with it now, and what it costs. -->
<script lang="ts">
  import { tick } from "svelte";

  import Button from "@torviello/design/src/ui/atoms/Button.svelte";

  import type { Model } from "./api";
  import type { Controls, ModelCall } from "./controls";
  import Downloading from "./Downloading.svelte";
  import { bytes, ms } from "./format";
  import Licence from "./Licence.svelte";
  import { actionsFor, type Action } from "./models";
  import { address } from "./route";

  interface Props {
    model: Model;
    controls: Controls;
    /** Memory the system can give now; null when it is not known. */
    left: number | null;
    /** Just added here, so a try is offered. */
    fresh?: boolean;
  }

  let { model, controls, left, fresh = false }: Props = $props();

  const BUTTONS: Record<Action, [string, ModelCall | null]> = {
    download: ["Download", "download"],
    retry: ["Download again", "download"],
    cancel: ["Cancel", "cancelDownload"],
    load: ["Load", "load"],
    unload: ["Unload", "unload"],
    delete: ["Delete", null],
    try: ["Try it", null],
  };

  let confirming = $state("");
  let root = $state<HTMLElement>();

  const off = $derived(!controls.up || !!controls.pending[model.id]);
  const label = (action: Action) => (action === "download" && model.size_bytes !== null ? `Download ${bytes(model.size_bytes)}` : BUTTONS[action][0]);
  const short = $derived(
    model.state !== "loaded" && model.memory_bytes !== null && left !== null && model.memory_bytes > left
      ? `This model needs ${bytes(model.memory_bytes)} of memory and about ${bytes(left)} is left. Unload another model first.`
      : "",
  );

  /** The pressed button is often gone afterwards; focus stays with the actions. */
  async function keepFocus(selector = "button:not(:disabled)"): Promise<void> {
    await tick();
    (root?.querySelector<HTMLElement>(selector) ?? root)?.focus();
  }

  function press(action: Action): void {
    const call = BUTTONS[action][1];
    if (action === "try") location.hash = address("playground", model.id);
    else if (action === "delete") {
      confirming = model.id;
      void keepFocus("[data-keep] button");
    } else if (call) {
      controls.run(model.id, call);
      void keepFocus();
    }
  }

  function keep(): void {
    confirming = "";
    void keepFocus("[data-delete] button");
  }

  function remove(): void {
    confirming = "";
    controls.run(model.id, "remove");
    void keepFocus();
  }
</script>

<div class="section">
  <h2>{model.name}</h2>
  <p class="tv-type-muted">{model.description}</p>
  <div class="actions" bind:this={root} tabindex="-1">
    {#if confirming === model.id}
      <p>Delete {model.name}? Its files ({bytes(model.size_bytes)}) are removed from this computer.</p>
      <Button label="Delete {model.name}" variant="quiet" size="compact" disabled={off} onclick={remove} />
      <span data-keep><Button label="Keep it" variant="quiet" size="compact" onclick={keep} /></span>
    {:else}
      {#if fresh && model.state === "ready"}
        <Button label="Try it" size="compact" disabled={off} onclick={() => ((location.hash = address("playground", model.id)), controls.run(model.id, "load"))} />
      {/if}
      {#each actionsFor(model.state) as action, i (action)}
        <span data-delete={action === "delete" || undefined}>
          <Button label={label(action)} variant={i === 0 && action !== "cancel" && !(fresh && model.state === "ready") ? "primary" : "quiet"} size="compact" disabled={off} onclick={() => press(action)} />
        </span>
      {/each}
    {/if}
  </div>
  <p class="why" role="alert">{controls.errors[model.id] ?? ""}</p>
  {#if model.state === "failed" && model.error}<p class="why">{model.error} Download it again.</p>{/if}
  {#if model.state === "downloading"}<Downloading {model} />{/if}
  {#if model.state === "loading"}<p role="status">Loading it into memory…</p>{/if}
  {#if short}<p class="why">{short}</p>{/if}
</div>
<div class="section">
  <dl>
    <div><dt class="tv-type-muted">Task</dt><dd>{model.task === "detection" ? "Detect" : "Classify"}</dd></div>
    <div><dt class="tv-type-muted">Download</dt><dd class="tv-mono">{bytes(model.size_bytes)}</dd></div>
    <div><dt class="tv-type-muted">Memory when loaded</dt><dd class="tv-mono">{bytes(model.memory_bytes)}</dd></div>
    <div><dt class="tv-type-muted">Speed</dt><dd class="tv-mono">{model.speed_ms === null ? "not known" : ms(model.speed_ms)}</dd></div>
    {#if model.measured_on}<div><dt class="tv-type-muted">Measured on</dt><dd>{model.measured_on}</dd></div>{/if}
    <div><dt class="tv-type-muted">From</dt><dd>{model.source === "user" ? "Your file" : model.recommended ? "Catalog, recommended" : "Catalog"}</dd></div>
    <div><dt class="tv-type-muted">Licence</dt><dd><Licence licence={model.licence} /></dd></div>
  </dl>
  {#if model.licence?.note}<p class="tv-type-muted">{model.licence.note}</p>{/if}
</div>

<style>
  .section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-3);
    padding: var(--tv-space-4);
    border-bottom: 1px solid var(--tv-border-glass);
    overflow-wrap: anywhere;
  }

  .section:last-child {
    border-bottom: 0;
  }

  h2,
  p {
    margin: 0;
  }

  h2 {
    font-size: var(--tv-size-base);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--tv-space-2);
  }

  .why {
    color: var(--tv-accent-orange-light);
  }

  .why:empty {
    display: none;
  }

  dl {
    display: grid;
    gap: var(--tv-space-2);
    margin: 0;
  }

  dl div {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--tv-space-4);
  }

  dd {
    margin: 0;
    text-align: right;
  }
</style>
