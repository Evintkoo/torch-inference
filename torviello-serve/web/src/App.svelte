<!-- Copyright (c) 2026 Torviello. -->
<!-- The shell: header, engine notice, one screen at a time. It keeps what the
     server last said, and it is the one place that acts on models. -->
<script lang="ts">
  import { onMount } from "svelte";

  import Button from "@torviello/design/src/ui/atoms/Button.svelte";

  import { createApi, type Model, type Status } from "./api";
  import Header from "./Header.svelte";
  import { firstOffer, isBusy } from "./models";
  import Models from "./Models.svelte";
  import Playground from "./Playground.svelte";
  import { poll } from "./poll";
  import { address, parse, TABS } from "./route";
  import type { Controls, ModelCall } from "./controls";

  interface Props {
    /** Where Serve answers; empty for the server that sent the page. */
    base?: string;
    /** Milliseconds between questions; the contract's by default. */
    pace?: { busy: number; idle: number };
  }

  let { base = "", pace = { busy: 1000, idle: 5000 } }: Props = $props();

  // one server for the life of the page
  // svelte-ignore state_referenced_locally
  const api = createApi(base);

  let route = $state(parse(location.hash));
  let chosen = $state(parse(location.hash).model);
  let status = $state<Status | null>(null);
  let models = $state<Model[] | null>(null);
  let diskFree = $state<number | null>(null);
  let unreachable = $state(false);
  let listError = $state("");
  const errors = $state<Record<string, string>>({});
  const pending = $state<Record<string, boolean>>({});

  const up = $derived(!unreachable && status?.engine.state === "running");
  const offer = $derived(models ? firstOffer(models) : null);

  /** First start: the model to load as soon as its download ends. */
  let wanted = "";
  let poller: ReturnType<typeof poll> | undefined;

  async function ask(): Promise<void> {
    const [health, list] = await Promise.allSettled([api.status(), api.models()]);
    unreachable = health.status === "rejected";
    if (health.status === "fulfilled") status = health.value;
    listError = list.status === "rejected" ? (list.reason as Error).message : "";
    if (list.status === "rejected") return;
    models = list.value.models;
    diskFree = list.value.disk_free_bytes;

    const first = firstOffer(models);
    if (first?.state === "downloading") wanted = first.id;
    if (wanted && models.some((m) => m.id === wanted && m.state === "ready")) {
      const id = wanted;
      wanted = "";
      if (route.tab === "playground") location.hash = address("playground", id);
      void run(id, "load");
    }
  }

  async function run(id: string, call: ModelCall): Promise<void> {
    if (call === "download" && offer?.id === id) wanted = id;
    if (call === "cancelDownload" && wanted === id) wanted = "";
    pending[id] = true;
    errors[id] = "";
    try {
      await api[call](id);
    } catch (error) {
      errors[id] = (error as Error).message;
    }
    await poller?.now();
    pending[id] = false;
  }

  async function restart(): Promise<void> {
    try {
      await api.restartEngine();
    } catch (error) {
      listError = (error as Error).message;
    }
    await poller?.now();
  }

  const controls: Controls = {
    get up() {
      return up;
    },
    errors,
    pending,
    run: (id, call) => void run(id, call),
  };

  function onhashchange(): void {
    route = parse(location.hash);
    if (route.tab === "playground" && route.model) chosen = route.model;
  }

  $effect(() => {
    document.title = `${TABS.find((t) => t.id === route.tab)!.label} · Torviello Serve`;
  });

  onMount(() => {
    poller = poll(ask, () => (models && isBusy(models) ? pace.busy : pace.idle));
    return poller.stop;
  });
</script>

<svelte:window {onhashchange} />

<Header tab={route.tab} engine={status?.engine ?? null} {unreachable} />

<main class="tv-wrap app">
  <div class="app__notice" role="status">
    {#if unreachable}
      <p>Torviello Serve is not answering. Start it again; this page reconnects by itself.</p>
    {:else if status && status.engine.state !== "running"}
      <p>
        {#if status.engine.state === "stopped"}The engine is stopped. {status.engine.reason ?? ""}
        {:else if status.engine.state === "starting"}The engine is starting.
        {:else}The engine stopped and is starting again.{/if}
      </p>
      {#if status.engine.state === "stopped"}
        <Button label="Start the engine again" variant="ghost" onclick={restart} />
      {/if}
    {:else if listError}
      <p>{listError}</p>
    {/if}
  </div>

  <div hidden={route.tab !== "playground"}>
    <Playground {api} {models} {controls} {chosen} active={route.tab === "playground"} origin={base || location.origin} />
  </div>
  {#if route.tab === "models"}
    <Models {api} {models} {controls} {diskFree} onadded={() => poller?.now()} />
  {/if}
</main>

<style>
  .app {
    padding-block: var(--tv-space-8) var(--tv-space-16);
  }

  .app__notice:not(:has(p)) {
    display: none;
  }

  .app__notice {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--tv-space-3);
    margin-bottom: var(--tv-space-8);
    padding: var(--tv-space-4) var(--tv-space-6);
    border: 1px solid var(--tv-accent-orange-light);
    border-radius: var(--tv-radius-panel);
  }

  .app__notice p {
    margin: 0;
    overflow-wrap: anywhere;
  }
</style>
