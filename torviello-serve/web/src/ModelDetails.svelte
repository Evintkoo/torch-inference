<!-- Copyright (c) 2026 Torviello. -->
<!-- The selected model: what can be done with it now, and what it costs. -->
<script lang="ts">
  import { tick } from "svelte";

  import Button from "@torviello/design/src/ui/atoms/Button.svelte";

  import type { Model } from "./api";
  import type { Controls, ModelCall } from "./controls";
  import Downloading from "./Downloading.svelte";
  import { bytes, memory, ms } from "./format";
  import Licence from "./Licence.svelte";
  import RunsOn from "./RunsOn.svelte";
  import TakingLong from "./TakingLong.svelte";
  import { actionsFor, type Action } from "./models";
  import { address } from "./route";

  interface Props {
    model: Model;
    controls: Controls;
    /** The computer's memory; null when it is not known. */
    computer: number | null;
    /** Memory the system can give now; null when it is not known. */
    left: number | null;
    /** Another model is loaded, so unloading it would free memory. */
    others: boolean;
    /** What the engine would choose for a new model. */
    engineDevice: string | null;
    /** Just added here, so a try is offered. */
    fresh?: boolean;
  }

  let { model, controls, computer, left, others, engineDevice, fresh = false }: Props = $props();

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
  const short = $derived.by(() => {
    const needs = model.memory_bytes;
    if (model.state === "loaded" || needs === null) return "";
    if (computer !== null && needs > computer) {
      return `This model needs ${memory(needs)} of memory, more than this computer has (${memory(computer)}).`;
    }
    return left !== null && needs > left
      ? `This model needs ${memory(needs)} of memory and about ${memory(left)} is left. ${others ? "Unload another model" : "Close other programs"} first.`
      : "";
  });

  /** The question moves the focus on purpose; the frame looks after the rest. */
  async function focusOn(selector: string): Promise<void> {
    await tick();
    root?.querySelector<HTMLElement>(selector)?.focus();
  }

  function press(action: Action): void {
    const call = BUTTONS[action][1];
    if (action === "try") location.hash = address("playground", model.id);
    else if (action === "delete") {
      confirming = model.id;
      void focusOn("[data-keep] button");
    } else if (call) controls.run(model.id, call);
  }

  function keep(): void {
    confirming = "";
    void focusOn("[data-delete] button");
  }

  async function remove(): Promise<void> {
    const id = model.id;
    const pane = root?.closest("[data-region]");
    confirming = "";
    await controls.run(id, "remove");
    await tick();
    // refused: back to the button that asked, unless the person has moved on
    if (controls.errors[id] && model.id === id && (document.activeElement === document.body || pane?.contains(document.activeElement))) {
      void focusOn("[data-delete] button");
    }
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key !== "Escape") return;
    event.preventDefault();
    keep();
  }
</script>

<div class="section">
  <h2>{model.name}</h2>
  <p class="tv-type-muted">{model.description}</p>
  <div class="actions" bind:this={root}>
    {#if confirming === model.id}
      <!-- svelte-ignore a11y_interactive_supports_focus -->
      <div class="ask" role="alertdialog" aria-label="Delete {model.name}" aria-describedby="delete-question" {onkeydown}>
        <p id="delete-question">Delete {model.name}? Its files ({bytes(model.size_bytes)}) are removed from this computer.</p>
        <Button label="Delete {model.name}" variant="quiet" size="compact" disabled={off} onclick={remove} />
        <span data-keep><Button label="Keep it" variant="quiet" size="compact" onclick={keep} /></span>
      </div>
    {:else}
      {#if fresh && model.state === "ready"}
        <Button label="Try it" size="compact" disabled={off} onclick={() => ((location.hash = address("playground", model.id)), controls.run(model.id, "load"))} />
      {/if}
      {#each actionsFor(model) as action, i (action)}
        <span data-delete={action === "delete" || undefined}>
          <Button label={label(action)} variant={i === 0 && action !== "cancel" && !(fresh && model.state === "ready") ? "primary" : "quiet"} size="compact" disabled={off} onclick={() => press(action)} />
        </span>
      {/each}
    {/if}
  </div>
  <p class="tv-alert" role="alert">{controls.errors[model.id] ?? ""}</p>
  {#if controls.slow[model.id]}<TakingLong onstop={() => controls.stop(model.id)} />{/if}
  {#if model.state === "failed" && model.error && model.error !== controls.errors[model.id]}<p class="tv-alert">{model.error}</p>{/if}
  {#if model.state === "downloading"}<Downloading {model} />{/if}
  {#if model.state === "loading"}<p data-next tabindex="-1">Loading it into memory…</p>{/if}
  {#if short}<p class="tv-alert">{short}</p>{/if}
</div>
<div class="section">
  {#if model.state === "loaded" && model.runs_on}<RunsOn {model} {engineDevice} />{/if}
  <dl>
    <div><dt class="tv-type-muted">Task</dt><dd>{model.task === "detection" ? "Detect" : "Classify"}</dd></div>
    <div><dt class="tv-type-muted">{model.source === "user" ? "File size" : "Download"}</dt><dd class="tv-mono">{bytes(model.size_bytes)}</dd></div>
    <div><dt class="tv-type-muted">Memory when loaded</dt><dd class="tv-mono">{memory(model.memory_bytes)}</dd></div>
    <div><dt class="tv-type-muted">Speed on the processor</dt><dd class="tv-mono">{model.speed_ms === null ? "not known" : ms(model.speed_ms)}</dd></div>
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

  .ask {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tv-space-2);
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
