<!-- Copyright (c) 2026 Torviello. -->
<!-- Every model, catalog and own, with only what can be done to it now. -->
<script lang="ts">
  import { tick } from "svelte";

  import Heading from "@torviello/design/src/typography/Heading.svelte";
  import TextButton from "@torviello/design/src/ui/atoms/TextButton.svelte";
  import DataTable from "@torviello/design/src/ui/molecules/DataTable.svelte";
  import StatusPill from "@torviello/design/src/ui/molecules/StatusPill.svelte";

  import AddModel from "./AddModel.svelte";
  import type { Api, Model, ModelState } from "./api";
  import type { Controls, ModelCall } from "./controls";
  import Downloading from "./Downloading.svelte";
  import { bytes } from "./format";
  import Licence from "./Licence.svelte";
  import { actionsFor, type Action } from "./models";
  import { address } from "./route";

  interface Props {
    api: Api;
    models: readonly Model[] | null;
    controls: Controls;
    diskFree: number | null;
    onadded: () => void;
  }

  let { api, models, controls, diskFree, onadded }: Props = $props();

  const columns = [
    { key: "name", label: "Model" },
    { key: "task", label: "Task" },
    { key: "size", label: "Size", numeric: true },
    { key: "memory", label: "Memory", numeric: true },
    { key: "licence", label: "Licence" },
    { key: "state", label: "State" },
    { key: "actions", label: "Actions" },
  ];
  const STATES: Record<ModelState, ["ok" | "busy" | "bad" | "off", string]> = {
    absent: ["off", "Not downloaded"],
    downloading: ["busy", "Downloading"],
    ready: ["off", "On this computer"],
    loading: ["busy", "Loading"],
    loaded: ["ok", "Loaded"],
    failed: ["bad", "Failed"],
  };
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
  let list: HTMLElement;

  const rows = $derived((models ?? []).map((model) => ({ id: model.id, model })));

  const actions = (id: string) =>
    [...list.querySelectorAll<HTMLElement>("[data-actions]")].find((e) => e.dataset.actions === id);

  /** The pressed button is often gone afterwards; focus stays in its row. */
  async function keepFocus(id: string, selector = "button:not(:disabled)"): Promise<void> {
    await tick();
    const row = actions(id);
    (row?.querySelector<HTMLElement>(selector) ?? row)?.focus();
  }

  function press(model: Model, action: Action): void {
    const call = BUTTONS[action][1];
    if (action === "try") location.hash = address("playground", model.id);
    else if (action === "delete") {
      confirming = model.id;
      void keepFocus(model.id, "[data-keep]");
    } else if (call) {
      controls.run(model.id, call);
      void keepFocus(model.id);
    }
  }

  function keep(id: string): void {
    confirming = "";
    void keepFocus(id, "[data-delete]");
  }

  function remove(id: string): void {
    confirming = "";
    controls.run(id, "remove");
    void keepFocus(id);
  }
</script>

<Heading lines={["Models"]} variant="page" />
<div class="list" bind:this={list}>
  {#if diskFree !== null}
    <p class="tv-type-meta">{bytes(diskFree)} free on this computer's disk.</p>
  {/if}
  {#snippet cell(row: Record<string, unknown>, column: { key: string })}
    {@const model = row.model as Model}
    {@const off = !controls.up || !!controls.pending[model.id]}
    {#if column.key === "name"}
      <span class="name">{model.name}</span>
      <span class="tv-type-meta note">{model.description}</span>
      {#if model.source === "user"}<span class="tv-type-meta note">Yours</span>{/if}
      {#if model.recommended}<span class="tv-type-meta note">Recommended</span>{/if}
    {:else if column.key === "task"}
      <span class="whole">{model.task === "detection" ? "Detect" : "Classify"}</span>
    {:else if column.key === "size"}
      {bytes(model.size_bytes)}
    {:else if column.key === "memory"}
      {bytes(model.memory_bytes)}
    {:else if column.key === "licence"}
      <span class="whole"><Licence licence={model.licence} /></span>
    {:else if column.key === "state"}
      <StatusPill state={STATES[model.state][0]} label={STATES[model.state][1]} />
      {#if model.state === "downloading"}<Downloading {model} />{/if}
      {#if model.state === "failed" && model.error}<span class="tv-size-sm why">{model.error}</span>{/if}
    {:else}
      <div class="actions" data-actions={model.id} tabindex="-1">
        {#if confirming === model.id}
          <span class="tv-size-sm">Delete {model.name}? Its files are removed from this computer.</span>
          <TextButton disabled={off} onclick={() => remove(model.id)}>Delete</TextButton>
          <TextButton tone="plain" data-keep onclick={() => keep(model.id)}>Keep</TextButton>
        {:else}
          {#each actionsFor(model.state) as action (action)}
            <TextButton
              tone={action === "delete" || action === "cancel" || action === "unload" ? "plain" : "accent"}
              data-delete={action === "delete" || undefined}
              aria-label="{BUTTONS[action][0]} {model.name}"
              disabled={off}
              onclick={() => press(model, action)}
            >{BUTTONS[action][0]}</TextButton>
          {/each}
        {/if}
      </div>
      <span class="tv-size-sm why" role="alert">{controls.errors[model.id] ?? ""}</span>
    {/if}
  {/snippet}
  <DataTable caption="Catalog and your own models" {columns} {rows} rowKey="id" {cell} empty={models ? "There are no models yet." : "Looking for models…"} />
</div>

<AddModel {api} up={controls.up} {onadded} />

<style>
  .list {
    margin-bottom: var(--tv-space-16);
  }

  .name,
  .note,
  .why {
    display: block;
  }

  /* short words the table must not break apart to make room for names */
  .whole,
  .actions :global(button) {
    white-space: nowrap;
  }

  .note {
    font-weight: var(--tv-weight-regular);
  }

  .why {
    color: var(--tv-accent-orange-light);
  }

  .why:empty {
    display: none;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 var(--tv-space-4);
  }

  /* the plain buttons pad themselves; the first one lines up with the column */
  .actions :global(.tv-text-button--plain) {
    padding: 0;
  }

  .list :global(.tv-text-link) {
    min-height: 0;
  }
</style>
