<!-- Copyright (c) 2026 Torviello. -->
<!-- Every model, catalog and own: what uses the memory, a row each, and the
     selected one beside the list. -->
<script lang="ts">
  import { tick } from "svelte";

  import AppScreen from "@torviello/design/src/layout/AppScreen.svelte";
  import Button from "@torviello/design/src/ui/atoms/Button.svelte";
  import DataTable from "@torviello/design/src/ui/molecules/DataTable.svelte";
  import MemoryBar from "@torviello/design/src/ui/molecules/MemoryBar.svelte";
  import StatusPill from "@torviello/design/src/ui/molecules/StatusPill.svelte";

  import AddModel from "./AddModel.svelte";
  import type { Api, Model, ModelState } from "./api";
  import type { Controls } from "./controls";
  import Downloading from "./Downloading.svelte";
  import { bytes } from "./format";
  import { memoryParts } from "./memory";
  import ModelDetails from "./ModelDetails.svelte";
  import { address } from "./route";
  import SearchButton from "./SearchButton.svelte";

  interface Props {
    api: Api;
    models: readonly Model[] | null;
    controls: Controls;
    diskFree: number | null;
    /** Long enough has passed to say that the list is being fetched. */
    waited: boolean;
    computerMemory: number | null;
    availableMemory: number | null;
    engineMemory: number | null;
    /** The addresses of the usual names, for a model of one's own. */
    labels: { imagenet: string; coco: string };
    /** The model named by the address, if any. */
    wanted: string;
    /** The form for a model of one's own is open. */
    adding?: boolean;
    onsearch: () => void;
    onadded: () => Promise<void>;
  }

  let { api, models, controls, diskFree, waited, computerMemory, availableMemory, engineMemory, labels, wanted, adding = $bindable(false), onsearch, onadded }: Props = $props();

  const columns = [
    { key: "name", label: "Model" },
    { key: "task", label: "Task", minor: "first" as const },
    { key: "size", label: "Size", numeric: true, minor: true },
    { key: "memory", label: "Memory", numeric: true, minor: true },
    { key: "state", label: "State" },
  ];
  const STATES: Record<ModelState, ["ok" | "busy" | "bad" | "off", string]> = {
    absent: ["off", "Not downloaded"],
    downloading: ["busy", "Downloading"],
    ready: ["off", "On this computer"],
    loading: ["busy", "Loading"],
    loaded: ["ok", "Loaded"],
    failed: ["bad", "Failed"],
  };

  let side = $state<HTMLElement>();
  /** The model just added here, which is offered for a try. */
  let added = $state("");

  const rows = $derived((models ?? []).map((model) => ({ id: model.id, model })));
  const selected = $derived(
    adding ? null : (models?.find((m) => m.id === wanted) ?? models?.find((m) => m.state === "loaded") ?? models?.[0] ?? null),
  );
  const parts = $derived(memoryParts(models ?? [], engineMemory, selected));

  /** On a phone the details are below the list, so they are brought into view. */
  async function bring(): Promise<void> {
    await tick();
    if (window.matchMedia?.("(max-width: 820px)").matches) side?.scrollIntoView({ block: "nearest" });
  }

  let arriving = $state("");

  async function add(model: Model): Promise<void> {
    await onadded();
    added = arriving = model.id;
    location.hash = address("models", model.id);
  }

  // the form stays until the new model is the named one, or another would flash
  $effect(() => {
    if (!arriving || wanted !== arriving) return;
    arriving = "";
    adding = false;
    void bring();
  });

  function pick(id: string): void {
    adding = false;
    location.hash = address("models", id);
    void bring();
  }
</script>

{#snippet bar()}
  <h1>Models</h1>
  <span class="space"></span>
  <SearchButton onclick={onsearch} />
  <span data-opens="add"><Button label="Add your own" variant="quiet" size="compact" onclick={() => ((adding = true), void bring())} /></span>
{/snippet}

{#snippet cell(row: Record<string, unknown>, column: { key: string })}
  {@const model = row.model as Model}
  {#if column.key === "name"}
    <a class="name" href={address("models", model.id)} aria-current={selected?.id === model.id ? "true" : undefined} onclick={() => (adding = false)}>{model.name}</a>
    {#if model.source === "user"}<span class="yours tv-type-muted">Yours</span>{/if}
  {:else if column.key === "task"}
    <span class="tv-type-muted">{model.task === "detection" ? "Detect" : "Classify"}</span>
  {:else if column.key === "size"}
    <span class="whole">{bytes(model.size_bytes)}</span>
  {:else if column.key === "memory"}
    <span class="whole">{bytes(model.memory_bytes)}</span>
  {:else if model.state === "downloading"}
    <Downloading {model} short />
  {:else}
    <StatusPill state={STATES[model.state][0]} label={STATES[model.state][1]} bare />
  {/if}
{/snippet}

{#snippet details()}
  <div bind:this={side}>
    {#if adding}
      <AddModel {api} up={controls.up} usual={labels} onadded={add} onclose={() => (adding = false)} />
    {:else if selected}
      {#key selected.id}<ModelDetails model={selected} {controls} computer={computerMemory} left={availableMemory} others={!!models?.some((m) => m.state === "loaded" && m.id !== selected.id)} fresh={selected.id === added} />{/key}
    {:else}
      <p class="none tv-type-muted">{models ? "Select a model to see it here." : ""}</p>
    {/if}
  </div>
{/snippet}

<AppScreen label="Models" workLabel="Models list" {bar} details={models?.length || adding ? details : undefined}>
  <div class="list">
    {#if models}<MemoryBar total={computerMemory} {parts} format={bytes} />{/if}
    <DataTable caption="Catalog and your own models" {columns} {rows} rowKey="id" {cell} compact selected={selected?.id}
      onrow={(row) => pick(row.id as string)} empty={models ? "There are no models yet. Add your own." : waited ? "Looking for models…" : ""} />
    {#if diskFree !== null}<p class="tv-type-muted">{bytes(diskFree)} free on this computer's disk.</p>{/if}
  </div>
</AppScreen>

<style>
  h1 {
    margin: 0;
    font-size: var(--tv-size-base);
  }

  .space {
    margin-left: auto;
  }

  .list {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-6);
    padding: var(--tv-space-4);
  }

  p {
    margin: 0;
  }

  .none {
    padding: var(--tv-space-4);
  }

  .name {
    display: flex;
    align-items: center;
    min-height: 44px;
    color: var(--tv-text-primary);
    font-weight: var(--tv-weight-medium);
    text-decoration: none;
  }

  .yours {
    font-weight: var(--tv-weight-regular);
  }

  .whole {
    white-space: nowrap;
  }
</style>
